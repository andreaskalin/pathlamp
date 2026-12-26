//! Developer tasks. `cargo xtask ci` runs every quality gate.
//! `cargo xtask stress` repeats the timing-sensitive tests pinned to one
//! CPU, where races that a fast machine always wins show up.
//! `cargo xtask bench` runs the search budget tests and, on a release
//! build, the start-up, fuzzy and implicit-links budget tests, and prints
//! what they measured.
//! `cargo xtask size` builds the release binary without and with the
//! default features (`tree-sitter`) and prints its size in bytes each time; it is
//! run by hand, not by `ci` (P79).
//! `cargo xtask mux-smoke` runs pathlamp through real tmux and zellij
//! sessions; it is not part of `ci`, which passes without either.

mod affected;
mod busy;
mod canonicalize_grep;
mod chosen;
mod container;
mod died;
mod docs;
mod fixtures;
mod graph;
mod hostile_home;
mod licences;
mod mux;
mod no_c;
mod publish;
mod red;
mod runner;
mod rust_version;
mod scripts;
mod smoke;
mod temp_grep;
mod tempguard;
mod workspace;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

const USAGE: &str = "usage: xtask <fmt|clippy|windows-lint|mac-lint|test|temp-grep|canonicalize-grep|deny|no-c|rust-version|third-party|publish-metadata|scripts|docs|ci> \
     [--target <triple>] [--features <name,...>] [--no-default-features] [--root <dir>] [--deny-checks <check,...>] \
     [--bin <pathlamp>] [--script-timeout <secs>] [--check (docs)] [--affected <range> (ci)]\n       \
     xtask stress [--runs <N>] [--packages <name,...>] [--features <name,...>] [--root <dir>]\n       \
     xtask bench [--target <triple>] [--features <name,...>] [--root <dir>]\n       \
     xtask size [--target <triple>] [--features <name,...>] [--root <dir>]\n       \
     xtask mux-smoke [--any-version] [--target <triple>] [--root <dir>]\n       \
     xtask smoke [--bin <pathlamp>] [--target <triple>] [--root <dir>]\n       \
     xtask gen-large --bytes <N> [--kind <text|markdown|rust>] [--out <path>]\n       \
     xtask red <range> [--allow-none]\n       \
     xtask publish-check [--metadata-only] [--root <dir>]\n       \
     xtask ci-container [--engine <podman|docker>] [--fresh] [JOB...]";

/// Packages whose tests depend on timing: pseudo-terminals, signals,
/// sockets, the main loop, and the viewer's loop with its jobs and
/// events (two races were found there on 2026-10-15, neither by stress).
const STRESS_PACKAGES: [&str; 7] = [
    "pathlamp",
    "pathlamp-core",
    "pathlamp-platform",
    "pathlamp-ptytest",
    "pathlamp-rpc",
    "pathlamp-term",
    "pathlamp-tui",
];

/// Sub-tasks in the order `ci` runs them.
const CI_ORDER: [&str; 14] = [
    "fmt",
    "clippy",
    "windows-lint",
    "mac-lint",
    "test",
    "temp-grep",
    "canonicalize-grep",
    "deny",
    "no-c",
    "rust-version",
    "third-party",
    "publish-metadata",
    "scripts",
    "docs",
];

#[derive(Clone)]
struct Options {
    target: Option<String>,
    root: PathBuf,
    /// Restricts `deny` to these `cargo deny` checks (e.g. `licenses,bans`).
    /// Unset means the full default set, including advisories.
    deny_checks: Vec<String>,
    /// How often `stress` runs the tests.
    runs: usize,
    /// The packages `stress` tests.
    packages: Vec<String>,
    /// A ready `pathlamp` binary for `scripts`; unset means build one.
    bin: Option<PathBuf>,
    /// How long one script may run before it is killed.
    script_timeout: Duration,
    /// `mux-smoke` runs with tmux and zellij at other than the pinned
    /// versions, with a warning.
    any_version: bool,
    /// Cargo features every task that builds passes on (`--features`).
    features: Vec<String>,
    /// Builds without the default features (`--no-default-features`).
    no_default_features: bool,
    /// `docs` compares instead of writing.
    check: bool,
    /// The private temp directory of the test step (`ci` only).
    temp: Option<PathBuf>,
    /// `ci` runs the tests of the crates this range affects only.
    affected: Option<String>,
    /// The crates whose tests the test step builds and runs, and those
    /// of them with doc tests; unset means the whole workspace.
    test_only: Option<TestOnly>,
}

/// The crates `ci --affected` limits the test step to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TestOnly {
    packages: Vec<String>,
    with_docs: Vec<String>,
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(task) = args.next() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if task == "gen-large" {
        return fixtures::run_gen_large(args);
    }
    if task == "red" {
        let code = red::run(args);
        hostile_home::finish();
        return code;
    }
    if task == "publish-check" {
        return publish::run(args);
    }
    if task == "ci-container" {
        return container::run(args);
    }
    let Some(options) = parse_options(args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let result = match task.as_str() {
        "ci" => ci(&options),
        "stress" => stress(&options),
        "bench" => bench(&options),
        "size" => size(&options),
        "smoke" => smoke::run(&options)
            .then_some(())
            .ok_or_else(|| task.clone()),
        "mux-smoke" => mux::run(&options).then_some(()).ok_or_else(|| task.clone()),
        "fmt" | "clippy" | "windows-lint" | "mac-lint" | "test" | "temp-grep"
        | "canonicalize-grep" | "deny" | "no-c" | "rust-version" | "third-party"
        | "publish-metadata" | "scripts" | "docs" => run_named(&task, &options),
        _ => {
            eprintln!("unknown sub-command `{task}`\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    hostile_home::finish();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failed) => {
            eprintln!("xtask: {failed} failed");
            ExitCode::FAILURE
        }
    }
}

fn parse_options(mut args: impl Iterator<Item = String>) -> Option<Options> {
    let mut options = Options {
        target: None,
        root: Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()?
            .to_path_buf(),
        deny_checks: Vec::new(),
        runs: 10,
        packages: STRESS_PACKAGES.map(String::from).to_vec(),
        bin: None,
        script_timeout: Duration::from_secs(60),
        any_version: false,
        features: Vec::new(),
        no_default_features: false,
        check: false,
        temp: None,
        affected: None,
        test_only: None,
    };
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--target" => options.target = Some(args.next()?),
            "--root" => options.root = PathBuf::from(args.next()?),
            "--deny-checks" => {
                options.deny_checks = args.next()?.split(',').map(String::from).collect();
            }
            "--runs" => options.runs = args.next()?.parse().ok()?,
            "--packages" => {
                options.packages = args.next()?.split(',').map(String::from).collect();
            }
            "--bin" => options.bin = Some(PathBuf::from(args.next()?)),
            "--any-version" => options.any_version = true,
            "--check" => options.check = true,
            "--affected" => options.affected = Some(args.next()?),
            "--no-default-features" => options.no_default_features = true,
            "--features" => {
                options
                    .features
                    .extend(args.next()?.split(',').map(String::from));
            }
            "--script-timeout" => {
                options.script_timeout = Duration::from_secs(args.next()?.parse().ok()?);
            }
            _ => return None,
        }
    }
    Some(options)
}

fn ci(options: &Options) -> Result<(), String> {
    // Also here, so that a live red run stops `ci` before its first step.
    clear_before_build("ci", options)?;
    let private = tempguard::PrivateTemp::new().map_err(|e| format!("temp directory: {e}"))?;
    let test_only = match &options.affected {
        Some(range) => affected_tests(&options.root, range)?,
        None => None,
    };
    let options = Options {
        // `ci` only ever checks the generated documents; it never writes them.
        check: true,
        temp: Some(private.path().to_path_buf()),
        test_only,
        ..options.clone()
    };
    let cross = cross_lints_in_ci(std::env::consts::OS, std::env::consts::ARCH, &options);
    let ran = CI_ORDER.iter().try_for_each(|name| {
        match (matches!(*name, "windows-lint" | "mac-lint"), &cross) {
            (true, Err(reason)) => {
                println!("xtask: {name}: skipped, {reason}");
                Ok(())
            }
            _ => run_named(name, &options),
        }
    });
    // Checked after the whole run, on a pass and on a failure, so that the
    // directory is removed either way.
    match (ran, private.finish()) {
        (Err(failed), left) => {
            if let Err(left) = left {
                eprintln!("{left}");
            }
            Err(failed)
        }
        (Ok(()), Err(left)) => {
            eprintln!("{left}");
            Err("the temp directory check".to_string())
        }
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// The crates `ci --affected <range>` limits the tests to, printing which
/// they are and why; `None` when the range runs everything.
fn affected_tests(root: &Path, range: &str) -> Result<Option<TestOnly>, String> {
    let diff = Command::new("git")
        .current_dir(root)
        .args(affected::diff_args(range))
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !diff.status.success() {
        return Err(format!(
            "git diff {range}: {}",
            String::from_utf8_lossy(&diff.stderr).trim()
        ));
    }
    let changed: Vec<String> = String::from_utf8_lossy(&diff.stdout)
        .lines()
        .map(String::from)
        .collect();
    let metadata = workspace::workspace_metadata(root)?;
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let packages = workspace::packages_in(&metadata, &canonical);
    let scope = affected::scope(&changed, &packages, &affected::dependencies_in(&metadata));
    print!("{}", affected::describe(&scope));
    Ok(match scope {
        affected::Scope::Everything(_) => None,
        affected::Scope::Crates(members) => {
            let names: Vec<String> = members.into_iter().map(|member| member.name).collect();
            let with_docs = packages
                .iter()
                .filter(|package| package.has_lib && names.contains(&package.name))
                .map(|package| package.name.clone())
                .collect();
            Some(TestOnly {
                packages: names,
                with_docs,
            })
        }
    })
}

/// Runs one sub-task, announcing it first. `Err` carries the task name.
fn run_named(name: &str, options: &Options) -> Result<(), String> {
    println!("xtask: {name}");
    if matches!(
        name,
        "clippy"
            | "windows-lint"
            | "mac-lint"
            | "test"
            | "no-c"
            | "rust-version"
            | "scripts"
            | "docs"
    ) {
        clear_before_build(name, options)?;
    }
    let ok = match name {
        "fmt" => fmt(options),
        "clippy" => cargo(
            options,
            &["clippy", "--all-targets", "--", "-D", "warnings"],
            true,
        ),
        "windows-lint" => windows_lint(options),
        "mac-lint" => mac_lint(options),
        // Fetch every platform's crates first: tests read the whole
        // dependency graph offline (`cargo metadata --offline`), which a
        // fresh checkout has only partly downloaded.
        "test" => cargo(options, &["fetch", "--locked"], false) && test(options),
        "temp-grep" => temp_grep(options),
        "canonicalize-grep" => canonicalize_grep(options),
        "deny" => deny(options),
        "no-c" => no_c(options),
        "rust-version" => rust_version(options),
        "third-party" => third_party(options),
        "publish-metadata" => publish_metadata(options),
        "docs" => docs::run(options, options.check),
        _ => scripts::run(options),
    };
    if ok { Ok(()) } else { Err(name.to_string()) }
}

/// Clears what a killed `xtask red` left before `task` builds.
fn clear_before_build(task: &str, options: &Options) -> Result<(), String> {
    red::clear_before_build(&options.root).map_err(|why| {
        eprintln!("xtask: {task}: {why}");
        task.to_string()
    })
}

/// The feature arguments for `options`: `--no-default-features` where
/// it is set, then the `--features` pair with `extra` first where one
/// is given; empty when there is none.
fn feature_args(options: &Options, extra: Option<&str>) -> Vec<String> {
    feature_args_for(options, extra, options.no_default_features)
}

/// [`feature_args`] with `no_default_features` given.
fn feature_args_for(
    options: &Options,
    extra: Option<&str>,
    no_default_features: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    if no_default_features {
        args.push("--no-default-features".to_string());
    }
    let mut features: Vec<&str> = extra.into_iter().collect();
    for feature in &options.features {
        if !features.contains(&feature.as_str()) {
            features.push(feature);
        }
    }
    if !features.is_empty() {
        args.extend(["--features".to_string(), features.join(",")]);
    }
    args
}

/// `cargo fmt --check`, once per workspace package: one run over the
/// whole workspace hands rustfmt every target's file on one command
/// line, which on Windows passes the 32 767 character limit.
fn fmt(options: &Options) -> bool {
    let packages = match licences::cargo_metadata(
        &options.root,
        &["metadata", "--format-version", "1", "--no-deps"],
    )
    .and_then(|metadata| fmt_packages(&metadata))
    {
        Ok(packages) => packages,
        Err(problem) => {
            eprintln!("{problem}");
            return false;
        }
    };
    packages
        .iter()
        .all(|package| cargo(options, &["fmt", "--check", "-p", package], false))
}

/// The names of the workspace packages in `metadata` (`cargo metadata
/// --no-deps`), the ones `cargo fmt` runs for in turn.
fn fmt_packages(metadata: &str) -> Result<Vec<String>, String> {
    let metadata: serde_json::Value =
        serde_json::from_str(metadata).map_err(|e| format!("cannot parse cargo metadata: {e}"))?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("metadata has no packages")?;
    packages
        .iter()
        .map(|package| {
            package["name"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| "a package in metadata has no name".to_string())
        })
        .collect()
}

/// The Windows targets the `windows-lint` step accepts, gnu first. The
/// first one that is installed is used.
const WINDOWS_TARGETS: [&str; 2] = ["x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"];

/// The macOS target the `mac-lint` step checks against.
const MAC_TARGETS: [&str; 1] = ["aarch64-apple-darwin"];

/// Whether `cargo xtask ci` runs the cross-target lints (`windows-lint`
/// and `mac-lint`) on a host of `host_os` and `host_arch`, with `options`.
/// `Err` gives the reason they are left out. They run only on x86_64 Linux
/// and in a run with no flags that change the build, since their command
/// is fixed: any other run would only build the workspace again. Each lint
/// run by name always runs, where its target is installed.
fn cross_lints_in_ci(host_os: &str, host_arch: &str, options: &Options) -> Result<(), String> {
    if (host_os, host_arch) != ("linux", "x86_64") {
        return Err(format!(
            "they run only on x86_64 Linux, and the host is {host_os} {host_arch}"
        ));
    }
    if options.target.is_some() {
        return Err("--target is given, and the lints use their own targets".to_string());
    }
    if options.no_default_features {
        return Err(
            "--no-default-features is given, and the lints use their own flags".to_string(),
        );
    }
    if !options.features.is_empty() {
        return Err("--features is given, and the lints use their own flags".to_string());
    }
    Ok(())
}

/// The first of `targets` that `installed` (the output of `rustup target
/// list --installed`) lists, matched exactly.
fn first_installed_target<'a>(installed: &str, targets: &[&'a str]) -> Option<&'a str> {
    targets
        .iter()
        .copied()
        .find(|target| installed.lines().any(|line| line.trim() == *target))
}

/// Lints every target of the workspace for Windows, so that Windows-only
/// compile errors (mostly in test code) show up here and not in a CI run.
/// Where no Windows target is installed it says so and passes. `ci` runs it
/// only where [`cross_lints_in_ci`] allows.
fn windows_lint(options: &Options) -> bool {
    target_lint(options, "windows-lint", &WINDOWS_TARGETS, "target/win")
}

/// Lints every target of the workspace for macOS on Apple silicon, the way
/// `windows-lint` does. Without the target installed it says so and passes.
/// `ci` runs it only where [`cross_lints_in_ci`] allows.
fn mac_lint(options: &Options) -> bool {
    target_lint(options, "mac-lint", &MAC_TARGETS, "target/mac")
}

/// Runs clippy with `-D warnings` on all targets of the workspace for the
/// first of `targets` that is installed, in its own `target_dir`, so the
/// host build stays valid. It is without default features, as the
/// grammars are C that a cross compiler may not have. The command is
/// fixed: `--target` and `--features` of this run do not apply. Where none
/// of `targets` is installed it says so and passes.
fn target_lint(options: &Options, step: &str, targets: &[&str], target_dir: &str) -> bool {
    let installed = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default();
    let Some(target) = first_installed_target(&installed, targets) else {
        println!(
            "xtask: {step}: skipped, none of {} is installed (rustup target add {})",
            targets.join(", "),
            targets[0]
        );
        return true;
    };
    let mut command = Command::new(cargo_program());
    command.current_dir(&options.root).args([
        "clippy",
        "--keep-going",
        "--workspace",
        "--all-targets",
        "--no-default-features",
        "--target",
        target,
        "--target-dir",
        target_dir,
        "--",
        "-D",
        "warnings",
    ]);
    succeeded(&mut command)
}

/// Runs cargo in the workspace root. The target flag goes before any `--`.
fn cargo(options: &Options, args: &[&str], takes_target: bool) -> bool {
    succeeded(&mut cargo_command(options, args, takes_target))
}

/// The cargo command for `args`. The feature and target flags go before
/// any `--`.
fn cargo_command(options: &Options, args: &[&str], takes_target: bool) -> Command {
    let mut command = Command::new(cargo_program());
    command.current_dir(&options.root);
    if args.first() == Some(&"test") {
        hostile_home::apply(&mut command);
        if let Some(dir) = &options.temp {
            tempguard::apply(&mut command, dir);
        }
    }
    let split = args.iter().position(|a| *a == "--").unwrap_or(args.len());
    command.args(&args[..split]);
    if takes_target {
        command.args(feature_args(options, None));
    }
    if let (true, Some(target)) = (takes_target, &options.target) {
        command.args(["--target", target]);
    }
    command.args(&args[split..]);
    command
}

/// The `cargo test --no-run` that builds every test executable of the
/// workspace and names them in JSON on its standard output.
fn test_build_command(options: &Options) -> Command {
    let mut args = vec!["test"];
    match &options.test_only {
        Some(only) => {
            for name in &only.packages {
                args.extend(["-p", name]);
            }
        }
        None => args.push("--workspace"),
    }
    args.extend(["--no-run", "--message-format=json-render-diagnostics"]);
    cargo_command(options, &args, true)
}

/// The `cargo test --doc` that runs the workspace's doc tests.
fn doc_test_command(options: &Options) -> Option<Command> {
    let Some(only) = &options.test_only else {
        return Some(cargo_command(
            options,
            &["test", "--workspace", "--doc"],
            true,
        ));
    };
    if only.with_docs.is_empty() {
        return None;
    }
    let mut args = vec!["test", "--doc"];
    for name in &only.with_docs {
        args.extend(["-p", name]);
    }
    Some(cargo_command(options, &args, true))
}

/// The test step: builds every test executable once, then runs them
/// several at a time (see `runner`), printing each one's output whole
/// as it ends and the failures at the end.
fn test(options: &Options) -> bool {
    if options
        .test_only
        .as_ref()
        .is_some_and(|only| only.packages.is_empty())
    {
        println!("xtask: test: no affected crate, nothing to run");
        return true;
    }
    let mut build = test_build_command(options);
    build.stderr(Stdio::inherit());
    let ran = runner::test_workspace(
        build,
        doc_test_command(options),
        |exe| {
            options
                .test_only
                .as_ref()
                .is_none_or(|only| only.packages.contains(&exe.package))
        },
        options.temp.as_deref(),
        |_| {},
        |finished| {
            let verdict = if finished.success { "ok" } else { "FAILED" };
            println!("xtask: test: {} {verdict}", finished.name);
            print!("{}", finished.output);
            if let Some(line) = &finished.died {
                println!("xtask: {line}");
            }
        },
    );
    let report = match ran {
        Ok(finished) => runner::summary(&finished),
        Err(build) => Err(build),
    };
    match report {
        Ok(line) => {
            println!("{line}");
            true
        }
        Err(report) => {
            println!("{report}");
            false
        }
    }
}

/// `cargo deny check`, optionally restricted to the checks in `--deny-checks`.
fn deny(options: &Options) -> bool {
    let mut args = vec!["deny", "check"];
    args.extend(options.deny_checks.iter().map(String::as_str));
    cargo(options, &args, false)
}

/// The no-C check: it reads the graph of the build without default
/// features, whatever features this run builds with.
fn no_c(options: &Options) -> bool {
    match no_c::check_default(&options.root) {
        Ok(()) => true,
        Err(problems) => {
            eprintln!("{problems}");
            false
        }
    }
}

/// The rust-version check: it reads the graph of the default features,
/// whatever features this run builds with.
fn rust_version(options: &Options) -> bool {
    match rust_version::check_workspace(&options.root) {
        Ok(()) => true,
        Err(problems) => {
            eprintln!("{problems}");
            false
        }
    }
}

fn temp_grep(options: &Options) -> bool {
    match temp_grep::check(&options.root) {
        Ok(()) => true,
        Err(problems) => {
            eprintln!("{problems}");
            false
        }
    }
}

fn canonicalize_grep(options: &Options) -> bool {
    match canonicalize_grep::check(&options.root) {
        Ok(()) => true,
        Err(problems) => {
            eprintln!("{problems}");
            false
        }
    }
}

fn third_party(options: &Options) -> bool {
    match licences::check_third_party(&options.root) {
        Ok(()) => true,
        Err(problems) => {
            eprintln!("{problems}");
            false
        }
    }
}

fn publish_metadata(options: &Options) -> bool {
    match publish::check_metadata(&options.root) {
        Ok(()) => true,
        Err(problems) => {
            eprintln!("{problems}");
            false
        }
    }
}

/// The arguments of the `cargo test` that `stress` builds and runs.
fn stress_test_args(options: &Options) -> Vec<String> {
    let mut args = vec!["test".to_string(), "-q".into()];
    for package in &options.packages {
        args.extend(["-p".to_string(), package.clone()]);
    }
    args.extend(feature_args(options, None));
    if let Some(target) = &options.target {
        args.extend(["--target".to_string(), target.clone()]);
    }
    args
}

/// The `cargo test --no-run` that builds the stress tests.
fn stress_build_command(options: &Options, test: &[String]) -> Command {
    let mut build = Command::new(cargo_program());
    build.current_dir(&options.root).args(test).arg("--no-run");
    no_incremental(&mut build);
    hostile_home::apply(&mut build);
    build
}

/// One run of the stress tests, pinned to one CPU when `pinned`.
fn stress_run_command(options: &Options, test: &[String], pinned: bool) -> Command {
    let mut command = if pinned {
        let mut taskset = Command::new("taskset");
        taskset.args(["-c", "0"]).arg(cargo_program());
        taskset
    } else {
        Command::new(cargo_program())
    };
    command.current_dir(&options.root).args(test);
    no_incremental(&mut command);
    hostile_home::apply(&mut command);
    command
}

/// Turns incremental compilation off for a build made once: `red` and
/// `stress` never rebuild a little, so the incremental cache only costs
/// disk. The edit-test loop keeps it.
fn no_incremental(command: &mut Command) {
    command.env("CARGO_INCREMENTAL", "0");
}

/// Builds the tests of the stress packages once, then runs them
/// `options.runs` times, pinned to one CPU with `taskset` where it exists.
/// Every run must pass.
fn stress(options: &Options) -> Result<(), String> {
    println!("xtask: stress");
    clear_before_build("stress", options)?;
    let test = stress_test_args(options);
    if !succeeded(&mut stress_build_command(options, &test)) {
        return Err("stress".into());
    }
    let pinned = succeeded(
        Command::new("taskset")
            .arg("--version")
            .stdout(Stdio::null()),
    );
    let mut passed = 0;
    for _ in 0..options.runs {
        let mut command = stress_run_command(options, &test, pinned);
        if succeeded(&mut command) {
            passed += 1;
        }
    }
    let how = if pinned {
        "pinned to one CPU"
    } else {
        "not pinned: taskset not found"
    };
    println!(
        "xtask: stress: {passed} of {} runs passed, {how}",
        options.runs
    );
    if passed == options.runs {
        Ok(())
    } else {
        Err("stress".into())
    }
}

/// One test binary `bench` runs, and what of its output it shows.
struct BenchStep {
    package: &'static str,
    test: &'static str,
    /// What `bench` prints of the test's output: each line from this on
    /// (`-q` prints a test's dot before its output).
    prefix: &'static str,
    /// Built with `--release`.
    release: bool,
    /// Set for the test.
    env: &'static [(&'static str, &'static str)],
}

/// The steps of `bench`, in order. `pathlamp-core`'s search budget
/// tests generate a tree of 10 000 files and search it, and print the
/// time to the first batch and the peak memory; they fail above their
/// bounds (1 s, a memory ceiling, 200 ms to release a cancelled worker).
/// `pathlamp`'s start-up budget tests generate files of an ordinary size
/// and one of 2 MiB, and print the conditions and the time to the
/// viewer's first frame of each; on the release build they fail above
/// 200 ms (the target is 50 ms; in `ci`'s debug build, 2 s).
/// `pathlamp-search`'s fuzzy budget scores 100 000 generated paths for
/// three patterns and prints each time; on the release build it fails
/// above 100 ms. `pathlamp-core`'s file-finder budget times each
/// `search.files` call over a list of 100 000 paths in the debug build
/// and fails above a frame (16 ms).
const BENCH_STEPS: [BenchStep; 5] = [
    BenchStep {
        package: "pathlamp-core",
        test: "search_budget",
        prefix: "search.tree: ",
        release: false,
        env: &[],
    },
    BenchStep {
        package: "pathlamp",
        test: "startup_budget",
        prefix: "pathlamp: ",
        release: true,
        env: &[("PATHLAMP_BENCH_FIRST_FRAME_MS", "200")],
    },
    BenchStep {
        package: "pathlamp-search",
        test: "fuzzy_budget",
        prefix: "text.fuzzy: ",
        release: true,
        env: &[("PATHLAMP_BENCH_FUZZY_MS", "100")],
    },
    BenchStep {
        package: "pathlamp-core",
        test: "files_budget",
        prefix: "search.files: ",
        release: false,
        env: &[],
    },
    BenchStep {
        package: "pathlamp-tui",
        test: "implicit_links_budget",
        prefix: "view.weave: ",
        release: true,
        env: &[("PATHLAMP_BENCH_WEAVE_MS", "16")],
    },
];

/// Runs each of [`BENCH_STEPS`] and prints what it measured.
fn bench(options: &Options) -> Result<(), String> {
    println!("xtask: bench");
    BENCH_STEPS
        .iter()
        .try_for_each(|step| bench_step(step, options))
}

fn bench_step(step: &BenchStep, options: &Options) -> Result<(), String> {
    let Ok(output) = bench_command(step, options).output() else {
        return Err("bench".into());
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let measured = measured_lines(&stdout, step.prefix);
    if !output.status.success() || measured.is_empty() {
        print!("{stdout}");
        return Err("bench".into());
    }
    for line in measured {
        println!("{line}");
    }
    Ok(())
}

/// `cargo test` of one step's test binary, its output captured but for
/// the build's, which goes to the terminal.
fn bench_command(step: &BenchStep, options: &Options) -> Command {
    let mut command = Command::new(cargo_program());
    command.current_dir(&options.root).args([
        "test",
        "-q",
        "-p",
        step.package,
        "--test",
        step.test,
    ]);
    if step.release {
        command.arg("--release");
    }
    command.args(feature_args(options, None));
    if let Some(target) = &options.target {
        command.args(["--target", target]);
    }
    command
        .args(["--", "--nocapture"])
        .envs(step.env.iter().copied())
        .stderr(Stdio::inherit());
    command
}

/// The lines of `stdout` from `prefix` on, where they hold it.
fn measured_lines<'a>(stdout: &'a str, prefix: &str) -> Vec<&'a str> {
    stdout
        .lines()
        .filter_map(|line| line.find(prefix).map(|at| &line[at..]))
        .collect()
}

/// The builds `size` measures: a label and whether it has the default
/// features, tree-sitter among them.
const SIZE_BUILDS: [(&str, bool); 2] = [("without tree-sitter", false), ("with tree-sitter", true)];

/// Builds the release binary of each of [`SIZE_BUILDS`] and prints its
/// size.
fn size(options: &Options) -> Result<(), String> {
    println!("xtask: size");
    let mut lines = Vec::new();
    for (label, defaults) in SIZE_BUILDS {
        if !succeeded(&mut size_command(options, defaults)) {
            return Err("size".into());
        }
        let path = built_binary(options, "release");
        let bytes = std::fs::metadata(&path)
            .map_err(|e| format!("size: {}: {e}", path.display()))?
            .len();
        lines.push(size_line(label, bytes));
    }
    lines.iter().for_each(|line| println!("{line}"));
    Ok(())
}

/// `cargo build --release` of the `pathlamp` binary, with the default
/// features where `defaults` is set and without them otherwise.
fn size_command(options: &Options, defaults: bool) -> Command {
    let mut command = Command::new(cargo_program());
    command.current_dir(&options.root).args([
        "build",
        "--release",
        "--locked",
        "-p",
        "pathlamp",
        "--bin",
        "pathlamp",
    ]);
    command.args(feature_args_for(
        options,
        None,
        !defaults || options.no_default_features,
    ));
    if let Some(target) = &options.target {
        command.args(["--target", target]);
    }
    command
}

/// Where `cargo build` puts the `pathlamp` binary for `profile` (`debug`
/// or `release`): under `CARGO_TARGET_DIR` (relative to the root) or the
/// root's `target`, then the target triple where one is given. The name
/// is `pathlamp.exe` for a Windows target: the triple's, or the host's
/// when no triple is given.
fn built_binary(options: &Options, profile: &str) -> PathBuf {
    let mut path = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| options.root.join("target"), |dir| options.root.join(dir));
    if let Some(target) = &options.target {
        path.push(target);
    }
    path.push(profile);
    let windows = options
        .target
        .as_deref()
        .map_or(cfg!(windows), |target| target.contains("windows"));
    path.push(if windows { "pathlamp.exe" } else { "pathlamp" });
    path
}

/// What `size` prints of one build.
fn size_line(label: &str, bytes: u64) -> String {
    let mebibytes = bytes as f64 / (1024.0 * 1024.0);
    format!("xtask: size: {label}: {bytes} bytes ({mebibytes:.1} MiB)")
}

fn cargo_program() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

fn succeeded(command: &mut Command) -> bool {
    command.status().is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        parse_options(std::iter::empty()).unwrap()
    }

    /// The arguments of `command`. The tests only read them, so the
    /// hostile homes `cargo_command` made for it are removed here.
    fn args(command: &Command) -> Vec<String> {
        crate::hostile_home::finish_in_turn();
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    fn step(test: &str) -> &'static BenchStep {
        BENCH_STEPS
            .iter()
            .find(|step| step.test == test)
            .unwrap_or_else(|| panic!("bench has no step for {test}"))
    }

    fn with_features(features: &[&str]) -> Options {
        let mut options = options();
        options.features = features.iter().map(|f| f.to_string()).collect();
        options
    }

    fn musl(features: &[&str]) -> Options {
        let mut options = with_features(features);
        options.target = Some("x86_64-unknown-linux-musl".into());
        options
    }

    #[test]
    fn features_are_an_option_split_at_commas_and_empty_by_default() {
        assert!(options().features.is_empty());
        let given = parse_options(
            ["--features", "a,b", "--features", "c"]
                .map(String::from)
                .into_iter(),
        )
        .unwrap();
        assert_eq!(given.features, ["a", "b", "c"]);
    }

    #[test]
    fn no_default_features_is_a_flag_passed_on_before_the_features_and_the_target() {
        let mut given = parse_options(["--no-default-features".to_string()].into_iter())
            .expect("--no-default-features is an option");
        assert!(given.no_default_features);
        assert!(!options().no_default_features);
        given.target = Some("x86_64-unknown-linux-musl".into());
        given.features = vec!["a".into()];
        let test = args(&cargo_command(&given, &["test", "--workspace"], true));
        assert_eq!(
            test,
            [
                "test",
                "--workspace",
                "--no-default-features",
                "--features",
                "a",
                "--target",
                "x86_64-unknown-linux-musl"
            ]
        );
        assert!(USAGE.contains("--no-default-features"), "{USAGE}");
    }

    #[test]
    fn the_usage_shows_features() {
        assert!(USAGE.contains("--features"), "{USAGE}");
    }

    #[test]
    fn clippy_and_test_carry_the_features_before_the_target_and_the_separator() {
        let options = musl(&["tree-sitter"]);
        let clippy = args(&cargo_command(
            &options,
            &["clippy", "--all-targets", "--", "-D", "warnings"],
            true,
        ));
        assert_eq!(
            clippy,
            [
                "clippy",
                "--all-targets",
                "--features",
                "tree-sitter",
                "--target",
                "x86_64-unknown-linux-musl",
                "--",
                "-D",
                "warnings"
            ]
        );
        let test = args(&cargo_command(&options, &["test", "--workspace"], true));
        assert_eq!(
            test,
            [
                "test",
                "--workspace",
                "--features",
                "tree-sitter",
                "--target",
                "x86_64-unknown-linux-musl"
            ]
        );
    }

    #[test]
    fn several_features_are_one_comma_separated_argument() {
        let options = with_features(&["a", "b"]);
        let test = args(&cargo_command(&options, &["test"], true));
        assert_eq!(test, ["test", "--features", "a,b"]);
    }

    #[test]
    fn tasks_that_take_no_target_take_no_features() {
        let options = with_features(&["tree-sitter"]);
        for task in [["fmt", "--check"], ["fetch", "--locked"]] {
            let args = args(&cargo_command(&options, &task, false));
            assert!(!args.contains(&"--features".to_string()), "{args:?}");
        }
    }

    #[test]
    fn no_features_add_no_argument() {
        let test = args(&cargo_command(&options(), &["test", "--workspace"], true));
        assert_eq!(test, ["test", "--workspace"]);
    }

    #[test]
    fn the_docs_check_is_in_ci_after_scripts() {
        let at = |name| CI_ORDER.iter().position(|n| *n == name).unwrap();
        assert!(at("docs") > at("scripts"));
    }

    #[test]
    fn docs_takes_check_as_an_option_and_it_is_off_by_default() {
        assert!(!options().check);
        let given = parse_options(["--check".to_string()].into_iter()).unwrap();
        assert!(given.check);
    }

    #[test]
    fn the_tests_are_built_once_with_json_messages_the_features_and_the_target() {
        let options = musl(&["tree-sitter"]);
        assert_eq!(
            args(&test_build_command(&options)),
            [
                "test",
                "--workspace",
                "--no-run",
                "--message-format=json-render-diagnostics",
                "--features",
                "tree-sitter",
                "--target",
                "x86_64-unknown-linux-musl",
            ]
        );
    }

    #[test]
    fn affected_takes_a_range_and_is_off_by_default() {
        assert_eq!(options().affected, None);
        let given =
            parse_options(["--affected".to_string(), "main..story".into()].into_iter()).unwrap();
        assert_eq!(given.affected.as_deref(), Some("main..story"));
        assert!(parse_options(["--affected".to_string()].into_iter()).is_none());
    }

    fn only(packages: &[&str], with_docs: &[&str]) -> Option<TestOnly> {
        let names = |list: &[&str]| list.iter().map(|n| (*n).to_string()).collect();
        Some(TestOnly {
            packages: names(packages),
            with_docs: names(with_docs),
        })
    }

    #[test]
    fn limited_tests_are_built_for_those_packages_instead_of_the_workspace() {
        let mut options = options();
        options.test_only = only(&["a", "b"], &["a"]);
        assert_eq!(
            args(&test_build_command(&options)),
            [
                "test",
                "-p",
                "a",
                "-p",
                "b",
                "--no-run",
                "--message-format=json-render-diagnostics",
            ]
        );
    }

    #[test]
    fn limited_doc_tests_run_for_the_packages_with_a_library_only() {
        let mut options = options();
        options.test_only = only(&["a", "b"], &["a"]);
        assert_eq!(
            args(&doc_test_command(&options).unwrap()),
            ["test", "--doc", "-p", "a"]
        );
        options.test_only = only(&["b"], &[]);
        assert!(doc_test_command(&options).is_none());
    }

    #[test]
    fn the_doc_tests_run_with_the_features_the_target_and_the_private_temp_directory() {
        let mut options = musl(&["tree-sitter"]);
        options.temp = Some(std::env::temp_dir().join("xt-given"));
        let command = doc_test_command(&options).unwrap();
        assert_eq!(
            args(&command),
            [
                "test",
                "--workspace",
                "--doc",
                "--features",
                "tree-sitter",
                "--target",
                "x86_64-unknown-linux-musl",
            ]
        );
        assert!(command.get_envs().any(|(n, _)| n == "TMPDIR"));
    }

    #[test]
    fn the_test_command_gets_the_private_temp_directory_where_one_is_set() {
        let dir = std::env::temp_dir().join("xt-given");
        let mut options = options();
        options.temp = Some(dir.clone());
        let command = cargo_command(&options, &["test", "--workspace"], true);
        let _ = args(&command);
        for name in ["TMPDIR", "TMP", "TEMP"] {
            let value = command.get_envs().find(|(n, _)| *n == name);
            assert_eq!(value.and_then(|(_, v)| v), Some(dir.as_os_str()), "{name}");
        }
        let plain = cargo_command(&options, &["fmt", "--check"], false);
        let _ = args(&plain);
        assert!(plain.get_envs().all(|(n, _)| n != "TMPDIR"));
    }

    fn workspace_metadata() -> String {
        licences::cargo_metadata(
            &options().root,
            &["metadata", "--format-version", "1", "--no-deps"],
        )
        .unwrap()
    }

    #[test]
    fn fmt_runs_for_every_workspace_package() {
        let packages = fmt_packages(&workspace_metadata()).unwrap();
        for name in ["xtask", "pathlamp", "pathlamp-core", "pathlamp-tui"] {
            assert!(packages.iter().any(|p| p == name), "{name} in {packages:?}");
        }
        let metadata: serde_json::Value = serde_json::from_str(&workspace_metadata()).unwrap();
        let members = metadata["packages"].as_array().unwrap().len();
        assert_eq!(packages.len(), members);
    }

    /// rustfmt gets one path per target of the package. Windows allows
    /// 32 767 characters on a command line; the longest root a runner
    /// uses (`D:\a\pathlamp\pathlamp\`) and the quotes and spaces
    /// are counted in. What is left up to the limit is for a deeper
    /// checkout: about sixteen characters more in each path of the largest
    /// package.
    #[test]
    fn no_fmt_run_nears_the_windows_command_line_limit() {
        let metadata: serde_json::Value = serde_json::from_str(&workspace_metadata()).unwrap();
        let root = metadata["workspace_root"].as_str().unwrap().to_string();
        let wanted = fmt_packages(&workspace_metadata()).unwrap();
        assert!(!wanted.is_empty());
        for package in metadata["packages"].as_array().unwrap() {
            let name = package["name"].as_str().unwrap();
            if !wanted.iter().any(|w| w == name) {
                continue;
            }
            let line: usize = package["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| {
                    let src = t["src_path"].as_str().unwrap();
                    let relative = src.strip_prefix(&root).unwrap_or(src);
                    "D:\\a\\pathlamp\\pathlamp\\".len() + relative.len() + 3
                })
                .sum();
            assert!(line < 28_000, "{name}: {line} characters");
        }
    }

    #[test]
    fn the_windows_target_is_found_in_the_installed_list() {
        let list = "x86_64-pc-windows-gnu\nx86_64-unknown-linux-gnu\n";
        assert_eq!(
            first_installed_target(list, &WINDOWS_TARGETS),
            Some("x86_64-pc-windows-gnu")
        );
        assert_eq!(
            first_installed_target("x86_64-pc-windows-gnu", &WINDOWS_TARGETS),
            Some("x86_64-pc-windows-gnu")
        );
    }

    #[test]
    fn the_msvc_windows_target_is_found_when_gnu_is_not_installed() {
        let list = "x86_64-unknown-linux-gnu\nx86_64-pc-windows-msvc\n";
        assert_eq!(
            first_installed_target(list, &WINDOWS_TARGETS),
            Some("x86_64-pc-windows-msvc")
        );
    }

    #[test]
    fn the_gnu_windows_target_is_preferred_when_both_are_installed() {
        let list = "x86_64-pc-windows-msvc\nx86_64-pc-windows-gnu\n";
        assert_eq!(
            first_installed_target(list, &WINDOWS_TARGETS),
            Some("x86_64-pc-windows-gnu")
        );
    }

    #[test]
    fn no_windows_target_is_found_when_absent_or_only_similar() {
        assert_eq!(first_installed_target("", &WINDOWS_TARGETS), None);
        assert_eq!(
            first_installed_target("x86_64-unknown-linux-gnu\n", &WINDOWS_TARGETS),
            None
        );
        assert_eq!(
            first_installed_target("x86_64-pc-windows-gnullvm\n", &WINDOWS_TARGETS),
            None
        );
    }

    #[test]
    fn the_mac_target_is_found_only_when_installed() {
        assert_eq!(
            first_installed_target("aarch64-apple-darwin\n", &MAC_TARGETS),
            Some("aarch64-apple-darwin")
        );
        assert_eq!(
            first_installed_target("x86_64-pc-windows-msvc\n", &MAC_TARGETS),
            None
        );
    }

    #[test]
    fn the_windows_lint_runs_right_after_clippy() {
        let at = |name| CI_ORDER.iter().position(|n| *n == name).unwrap();
        assert_eq!(at("windows-lint"), at("clippy") + 1);
    }

    fn options_with(args: &[&str]) -> Options {
        parse_options(args.iter().map(|arg| arg.to_string())).unwrap()
    }

    #[test]
    fn the_cross_lints_run_in_ci_on_x86_64_linux_with_no_flags() {
        let plain = options_with(&[]);
        assert_eq!(cross_lints_in_ci("linux", "x86_64", &plain), Ok(()));
        let affected = options_with(&["--affected", "main..HEAD"]);
        assert_eq!(cross_lints_in_ci("linux", "x86_64", &affected), Ok(()));
    }

    #[test]
    fn the_cross_lints_are_left_out_on_any_other_host() {
        let plain = options_with(&[]);
        for (os, arch) in [
            ("linux", "aarch64"),
            ("macos", "aarch64"),
            ("macos", "x86_64"),
            ("windows", "x86_64"),
        ] {
            let reason = cross_lints_in_ci(os, arch, &plain).unwrap_err();
            assert!(reason.contains(os) && reason.contains(arch), "{reason}");
        }
    }

    #[test]
    fn the_cross_lints_are_left_out_for_a_target_or_features_run() {
        for args in [
            &["--target", "x86_64-unknown-linux-musl"][..],
            &["--no-default-features"][..],
            &["--features", "tree-sitter"][..],
        ] {
            let reason = cross_lints_in_ci("linux", "x86_64", &options_with(args)).unwrap_err();
            assert!(reason.contains(args[0]), "{reason}");
        }
    }

    #[test]
    fn the_mac_lint_runs_right_after_windows_lint() {
        let at = |name| CI_ORDER.iter().position(|n| *n == name).unwrap();
        assert_eq!(at("mac-lint"), at("windows-lint") + 1);
    }

    #[test]
    fn the_no_c_check_is_in_ci() {
        assert!(CI_ORDER.contains(&"no-c"));
    }

    /// The value of `key` in `command`; the hostile homes made for it
    /// are removed, as in [`args`].
    fn env_of(command: &Command, key: &str) -> Option<String> {
        crate::hostile_home::finish_in_turn();
        command
            .get_envs()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn stress_builds_and_runs_without_incremental_compilation() {
        let options = options();
        let test = stress_test_args(&options);
        for command in [
            stress_build_command(&options, &test),
            stress_run_command(&options, &test, true),
            stress_run_command(&options, &test, false),
        ] {
            assert_eq!(env_of(&command, "CARGO_INCREMENTAL").as_deref(), Some("0"));
        }
    }

    #[test]
    fn the_edit_test_loop_keeps_incremental_compilation() {
        let command = cargo_command(&options(), &["test"], true);
        assert_eq!(env_of(&command, "CARGO_INCREMENTAL"), None);
    }

    #[test]
    fn stress_tests_with_the_features_and_the_target() {
        let args = stress_test_args(&musl(&["tree-sitter"]));
        let tail = &args[args.len() - 4..];
        assert_eq!(
            tail,
            [
                "--features",
                "tree-sitter",
                "--target",
                "x86_64-unknown-linux-musl"
            ]
        );
        assert_eq!(args[..2], ["test", "-q"]);
    }

    #[test]
    fn bench_builds_with_the_features_before_the_target_and_the_test_arguments() {
        let options = musl(&["tree-sitter"]);
        let args = args(&bench_command(&BENCH_STEPS[0], &options));
        let at = args.iter().position(|a| a == "--features").unwrap();
        assert_eq!(
            args[at..],
            [
                "--features",
                "tree-sitter",
                "--target",
                "x86_64-unknown-linux-musl",
                "--",
                "--nocapture"
            ]
        );
    }

    #[test]
    fn size_adds_the_features_to_each_build() {
        let options = with_features(&["other"]);
        for defaults in [false, true] {
            let args = args(&size_command(&options, defaults));
            assert!(
                args.ends_with(&["--features".into(), "other".into()]),
                "{args:?}"
            );
        }
    }

    #[test]
    fn ci_does_not_measure_the_release_binary() {
        assert!(!CI_ORDER.contains(&"size"));
    }

    #[test]
    fn size_builds_the_release_binary_without_and_with_tree_sitter() {
        let options = options();
        let builds: Vec<_> = SIZE_BUILDS
            .iter()
            .map(|(_, defaults)| args(&size_command(&options, *defaults)))
            .collect();
        let release = [
            "build",
            "--release",
            "--locked",
            "-p",
            "pathlamp",
            "--bin",
            "pathlamp",
        ];
        assert_eq!(builds[1], release);
        let without: Vec<_> = release.iter().chain(&["--no-default-features"]).collect();
        assert_eq!(builds[0].iter().collect::<Vec<_>>(), without);
    }

    #[test]
    fn size_builds_for_the_target_where_one_is_given() {
        let options =
            parse_options(["--target".to_string(), "x86_64-unknown-linux-musl".into()].into_iter())
                .unwrap();
        let args = args(&size_command(&options, true));
        assert!(
            args.ends_with(&["--target".into(), "x86_64-unknown-linux-musl".into()]),
            "{args:?}"
        );
        let name = if cfg!(windows) {
            "pathlamp.exe"
        } else {
            "pathlamp"
        };
        let path = built_binary(&options, "release");
        assert!(
            path.ends_with(Path::new("x86_64-unknown-linux-musl/release").join(name)),
            "{path:?}"
        );
    }

    #[test]
    fn the_binary_is_pathlamp_exe_for_a_windows_target() {
        let options =
            parse_options(["--target".to_string(), "x86_64-pc-windows-msvc".into()].into_iter())
                .unwrap();
        let path = built_binary(&options, "debug");
        assert!(
            path.ends_with(Path::new("x86_64-pc-windows-msvc/debug/pathlamp.exe")),
            "{path:?}"
        );
    }

    #[test]
    fn size_measures_the_binary_in_the_release_directory() {
        let path = built_binary(&options(), "release");
        let name = if cfg!(windows) {
            "pathlamp.exe"
        } else {
            "pathlamp"
        };
        assert!(path.ends_with(Path::new("release").join(name)), "{path:?}");
    }

    #[test]
    fn size_prints_the_bytes_of_each_build_and_its_mebibytes() {
        assert_eq!(
            size_line("with tree-sitter", 25_165_824),
            "xtask: size: with tree-sitter: 25165824 bytes (24.0 MiB)"
        );
    }

    #[test]
    fn ci_does_not_run_the_multiplexer_smoke_tests() {
        assert!(!CI_ORDER.contains(&"mux-smoke"));
    }

    #[test]
    fn ci_does_not_run_the_smoke_which_the_windows_job_runs_instead_of_it() {
        assert!(!CI_ORDER.contains(&"smoke"));
        assert!(USAGE.contains("xtask smoke"));
    }

    #[test]
    fn any_version_is_an_option_and_off_by_default() {
        assert!(!options().any_version);
        let given = parse_options(["--any-version".to_string()].into_iter()).unwrap();
        assert!(given.any_version);
    }

    #[test]
    fn bench_runs_the_search_budget_first_as_it_was() {
        let first = &BENCH_STEPS[0];
        assert_eq!(
            (first.package, first.test),
            ("pathlamp-core", "search_budget")
        );
        let args = args(&bench_command(first, &options()));
        assert!(!args.contains(&"--release".to_string()), "{args:?}");
        assert!(
            args.ends_with(&["--".into(), "--nocapture".into()]),
            "{args:?}"
        );
    }

    #[test]
    fn bench_runs_the_startup_budget_on_a_release_build_with_200_ms() {
        let startup = step("startup_budget");
        assert_eq!(startup.package, "pathlamp");
        assert_eq!(startup.prefix, "pathlamp: ");
        let command = bench_command(startup, &options());
        let args = args(&command);
        for arg in [
            "test",
            "-p",
            "pathlamp",
            "--test",
            "startup_budget",
            "--release",
        ] {
            assert!(args.contains(&arg.to_string()), "{arg}: {args:?}");
        }
        assert!(
            args.ends_with(&["--".into(), "--nocapture".into()]),
            "{args:?}"
        );
        let threshold = command
            .get_envs()
            .find(|(name, _)| *name == "PATHLAMP_BENCH_FIRST_FRAME_MS")
            .and_then(|(_, value)| value);
        assert_eq!(threshold, Some(std::ffi::OsStr::new("200")));
    }

    #[test]
    fn bench_scores_the_capped_file_list_on_a_release_build_within_100_ms() {
        let fuzzy = step("fuzzy_budget");
        assert_eq!(fuzzy.package, "pathlamp-search");
        assert_eq!(fuzzy.prefix, "text.fuzzy: ");
        assert!(fuzzy.release);
        assert_eq!(fuzzy.env, [("PATHLAMP_BENCH_FUZZY_MS", "100")]);
    }

    #[test]
    fn bench_times_search_files_dispatch_on_a_debug_build() {
        let files = step("files_budget");
        assert_eq!(files.package, "pathlamp-core");
        assert_eq!(files.prefix, "search.files: ");
        assert!(!files.release);
    }

    #[test]
    fn bench_shows_the_measured_lines_from_their_prefix_on() {
        let stdout = "\nrunning 5 tests\n.pathlamp: first frame after 9 ms, markdown\n\
                      pathlamp: conditions: TERM=xterm\ntest result: ok.\n";
        assert_eq!(
            measured_lines(stdout, "pathlamp: "),
            [
                "pathlamp: first frame after 9 ms, markdown",
                "pathlamp: conditions: TERM=xterm"
            ]
        );
    }
}
