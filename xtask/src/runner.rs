//! The test runner of `test`, `ci` and `red`: builds every test
//! executable once (`cargo test --no-run`, the executables read from
//! cargo's JSON messages), runs them several at a time, each in its own
//! process, then runs the timing tests one at a time, and the doc tests.

use std::collections::HashSet;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::thread;

use serde_json::Value;

/// One test executable cargo built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestExe {
    pub package: String,
    /// The target's name, e.g. `search_budget` or `pathlamp_core`.
    pub target: String,
    /// The target's kind, e.g. `lib`, `bin` or `test`.
    pub kind: String,
    pub manifest_dir: PathBuf,
    pub executable: PathBuf,
}

/// The package name in a cargo package id: `name version (source)`, or
/// `source#version` where the name is the source's last segment, or
/// `source#name@version`.
fn package_name(id: &str) -> Option<String> {
    if id.contains(" (") {
        return id.split(' ').next().map(String::from);
    }
    let (source, fragment) = id.rsplit_once('#')?;
    match fragment.split_once('@') {
        Some((name, _)) => Some(name.to_string()),
        None => source.rsplit('/').next().map(String::from),
    }
}

/// The test executables in cargo's `--message-format=json` output.
pub fn executables(json: &str) -> Vec<TestExe> {
    let mut seen = HashSet::new();
    json.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["profile"]["test"] == true)
        .filter_map(|m| {
            Some(TestExe {
                package: package_name(m["package_id"].as_str()?)?,
                target: m["target"]["name"].as_str()?.to_string(),
                kind: m["target"]["kind"][0].as_str()?.to_string(),
                manifest_dir: Path::new(m["manifest_path"].as_str()?)
                    .parent()?
                    .to_path_buf(),
                executable: PathBuf::from(m["executable"].as_str()?),
            })
        })
        .filter(|exe| seen.insert(exe.executable.clone()))
        .collect()
}

/// Executables that run alone though their name does not end in
/// `_budget`: four with timing tests (a wall-clock ceiling, ratios of
/// times), and two that run `cargo build -p pathlamp` with default features in
/// the shared target directory (xtask's docs tests, the pty harness
/// tests), which would replace the binary the other tests are running,
/// whatever features they were built with.
const ALONE: [(&str, &str); 6] = [
    ("pathlamp-layout", "map_compact"),
    ("pathlamp-layout", "long_line_linear"),
    ("xtask", "docs"),
    ("pathlamp-ptytest", "harness"),
    ("pathlamp-source", "ansi_review"),
    ("pathlamp-core", "search_shown_cost"),
];

/// Whether `exe` runs alone, after the rest.
pub fn runs_alone(exe: &TestExe) -> bool {
    exe.target.ends_with("_budget") || ALONE.contains(&(exe.package.as_str(), exe.target.as_str()))
}

/// How many executables run at once on `cpus` CPUs: a quarter, since
/// each runs its tests on several threads, but two where there are two.
pub fn job_count(cpus: usize) -> usize {
    (cpus / 4).max(2).min(cpus).max(1)
}

/// The command that runs `exe` as `cargo test` would: in its package's
/// directory, with the package's variables, in the hostile home, and with
/// the temp directory variables pointed at `temp` where one is given.
/// A test that runs alone gets `--show-output`, so that the lines a
/// passing timing test prints reach the log.
pub fn exe_command(exe: &TestExe, temp: Option<&Path>) -> Command {
    let mut command = Command::new(&exe.executable);
    command
        .current_dir(&exe.manifest_dir)
        .env("CARGO", crate::cargo_program())
        .env("CARGO_MANIFEST_DIR", &exe.manifest_dir)
        .env("CARGO_MANIFEST_PATH", exe.manifest_dir.join("Cargo.toml"))
        .env("CARGO_PKG_NAME", &exe.package)
        .env("CARGO_CRATE_NAME", exe.target.replace('-', "_"));
    if runs_alone(exe) {
        command.arg("--show-output");
    }
    crate::hostile_home::apply(&mut command);
    if let Some(dir) = temp {
        crate::tempguard::apply(&mut command, dir);
    }
    command
}

/// One process the runner runs.
pub struct Job {
    pub name: String,
    pub command: Command,
}

/// What one job did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub name: String,
    pub success: bool,
    pub output: String,
}

/// Runs one job to its end, its standard output and then its standard
/// error kept as its output.
fn execute(mut job: Job) -> Finished {
    match job.command.stdin(Stdio::null()).output() {
        Ok(out) => Finished {
            name: job.name,
            success: out.status.success(),
            output: format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        },
        Err(e) => Finished {
            output: format!(
                "cannot run {}: {e}\n",
                Path::new(job.command.get_program()).display()
            ),
            name: job.name,
            success: false,
        },
    }
}

/// Runs `parallel` `jobs` at a time, then `alone` one at a time, calling
/// `done` as each ends.
pub fn run(
    parallel: Vec<Job>,
    alone: Vec<Job>,
    jobs: usize,
    mut done: impl FnMut(&Finished),
) -> Vec<Finished> {
    let mut finished = Vec::new();
    let mut record = |f: Finished| {
        done(&f);
        finished.push(f);
    };
    let queue = Mutex::new(parallel.into_iter());
    let (sender, received) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            let sender = sender.clone();
            let queue = &queue;
            scope.spawn(move || {
                loop {
                    let next = queue.lock().unwrap_or_else(|e| e.into_inner()).next();
                    let Some(job) = next else { break };
                    if sender.send(execute(job)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        received.into_iter().for_each(&mut record);
    });
    alone.into_iter().map(execute).for_each(&mut record);
    finished
}

/// The closing report: `Ok` with a count when every job passed, `Err`
/// listing each failed job with its output.
pub fn summary(finished: &[Finished]) -> Result<String, String> {
    let failed: Vec<&Finished> = finished.iter().filter(|f| !f.success).collect();
    if failed.is_empty() {
        let n = finished.len();
        return Ok(format!("xtask: test: {n} of {n} passed"));
    }
    let names: Vec<&str> = failed.iter().map(|f| f.name.as_str()).collect();
    let mut text = format!(
        "xtask: test: {} of {} failed: {}\n",
        failed.len(),
        finished.len(),
        names.join(", ")
    );
    for f in &failed {
        text.push_str(&format!("\n--- {} ---\n{}", f.name, f.output));
    }
    Err(text)
}

/// Builds every test executable with `build` (a `cargo test --no-run`
/// with JSON messages), then runs them, each as [`exe_command`] makes it,
/// and the doc tests (`doc`, none when `None`): the timing tests one at
/// a time after the rest. `only` limits the executables run to those of
/// the named packages (the build is of whatever `build` builds). `prepare`
/// is applied to every command first. `Err` carries the build's standard
/// error when the build fails.
pub fn test_workspace(
    mut build: Command,
    doc: Option<Command>,
    only: Option<&[String]>,
    temp: Option<&Path>,
    prepare: impl Fn(&mut Command),
    done: impl FnMut(&Finished),
) -> Result<Vec<Finished>, String> {
    prepare(&mut build);
    let out = build
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    // First, as it takes long.
    let mut parallel = Vec::new();
    if let Some(mut doc) = doc {
        prepare(&mut doc);
        parallel.push(Job {
            name: "doc tests".into(),
            command: doc,
        });
    }
    let mut alone = Vec::new();
    let exes = executables(&String::from_utf8_lossy(&out.stdout));
    for exe in exes
        .into_iter()
        .filter(|exe| only.is_none_or(|names| names.contains(&exe.package)))
    {
        let mut command = exe_command(&exe, temp);
        prepare(&mut command);
        let job = Job {
            name: format!("{} {} ({})", exe.package, exe.target, exe.kind),
            command,
        };
        if runs_alone(&exe) {
            alone.push(job);
        } else {
            parallel.push(job);
        }
    }
    let cpus = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    Ok(run(parallel, alone, job_count(cpus), done))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/w";

    fn artifact(
        package_id: &str,
        manifest: &str,
        kind: &str,
        name: &str,
        test: bool,
        exe: Option<&str>,
    ) -> String {
        serde_json::json!({
            "reason": "compiler-artifact",
            "package_id": package_id,
            "manifest_path": manifest,
            "target": {"kind": [kind], "crate_types": [kind], "name": name, "src_path": "x.rs", "test": true},
            "profile": {"opt_level": "0", "test": test},
            "features": [],
            "filenames": [],
            "executable": exe,
            "fresh": true,
        })
        .to_string()
    }

    fn exe(package: &str, target: &str, kind: &str) -> TestExe {
        TestExe {
            package: package.into(),
            target: target.into(),
            kind: kind.into(),
            manifest_dir: PathBuf::from(format!("{ROOT}/crates/{package}")),
            executable: PathBuf::from(format!("{ROOT}/target/debug/deps/{target}-0")),
        }
    }

    #[test]
    fn the_test_executables_are_read_with_package_target_and_manifest_dir() {
        let json = [
            artifact(
                "path+file:///w/crates/pathlamp-core#0.3.0",
                "/w/crates/pathlamp-core/Cargo.toml",
                "lib",
                "pathlamp_core",
                true,
                Some("/w/target/debug/deps/pathlamp_core-0"),
            ),
            artifact(
                "path+file:///w/crates/pathlamp-core#0.3.0",
                "/w/crates/pathlamp-core/Cargo.toml",
                "test",
                "search_budget",
                true,
                Some("/w/target/debug/deps/search_budget-0"),
            ),
            r#"{"reason":"build-finished","success":true}"#.to_string(),
        ]
        .join("\n");
        assert_eq!(
            executables(&json),
            [
                TestExe {
                    executable: "/w/target/debug/deps/pathlamp_core-0".into(),
                    ..exe("pathlamp-core", "pathlamp_core", "lib")
                },
                TestExe {
                    executable: "/w/target/debug/deps/search_budget-0".into(),
                    ..exe("pathlamp-core", "search_budget", "test")
                },
            ]
        );
    }

    #[test]
    fn artifacts_that_are_no_test_executable_are_left_out() {
        let json = [
            // A library built for the tests to link, not a test.
            artifact(
                "path+file:///w/crates/a#0.1.0",
                "/w/crates/a/Cargo.toml",
                "lib",
                "a",
                false,
                None,
            ),
            // The binary an integration test runs (CARGO_BIN_EXE_*).
            artifact(
                "path+file:///w/crates/a#0.1.0",
                "/w/crates/a/Cargo.toml",
                "bin",
                "a",
                false,
                Some("/w/target/debug/a"),
            ),
            // A dependency.
            artifact(
                "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0",
                "/home/u/.cargo/registry/src/serde-1.0.0/Cargo.toml",
                "lib",
                "serde",
                false,
                None,
            ),
            r#"{"reason":"compiler-message","message":{}}"#.to_string(),
            "not json at all".to_string(),
        ]
        .join("\n");
        assert_eq!(executables(&json), []);
    }

    #[test]
    fn the_package_name_comes_from_either_form_of_the_package_id() {
        let json = [
            // The name differs from the directory: `#name@version`.
            artifact(
                "path+file:///w/xtask-dir#xtask@0.3.0",
                "/w/xtask-dir/Cargo.toml",
                "bin",
                "xtask",
                true,
                Some("/w/x"),
            ),
            // The old form: `name version (source)`.
            artifact(
                "scratch 0.1.0 (path+file:///s)",
                "/s/Cargo.toml",
                "lib",
                "scratch",
                true,
                Some("/s/y"),
            ),
        ]
        .join("\n");
        let names: Vec<_> = executables(&json).into_iter().map(|e| e.package).collect();
        assert_eq!(names, ["xtask", "scratch"]);
    }

    #[test]
    fn an_executable_reported_twice_runs_once() {
        let one = artifact(
            "path+file:///w/a#0.1.0",
            "/w/a/Cargo.toml",
            "lib",
            "a",
            true,
            Some("/w/t/a-0"),
        );
        assert_eq!(executables(&format!("{one}\n{one}")).len(), 1);
    }

    #[test]
    fn budget_tests_and_the_named_timing_tests_run_alone() {
        for (package, target) in [
            ("pathlamp-core", "search_budget"),
            ("pathlamp", "startup_budget"),
            ("pathlamp-tui", "paste_search_budget"),
            ("pathlamp-search", "fuzzy_budget"),
            ("pathlamp-layout", "map_compact"),
            ("pathlamp-layout", "long_line_linear"),
            ("pathlamp-source", "ansi_review"),
            ("pathlamp-core", "search_shown_cost"),
            ("xtask", "docs"),
            ("pathlamp-ptytest", "harness"),
        ] {
            assert!(
                runs_alone(&exe(package, target, "test")),
                "{package} {target}"
            );
        }
        for (package, target, kind) in [
            ("pathlamp-core", "pathlamp_core", "lib"),
            ("pathlamp-tui", "keys_feed_sequence", "test"),
            ("pathlamp-core", "map_compact", "test"),
            ("pathlamp-layout", "budget_notes", "test"),
        ] {
            assert!(
                !runs_alone(&exe(package, target, kind)),
                "{package} {target}"
            );
        }
    }

    #[test]
    fn the_job_count_is_a_quarter_of_the_cpus_and_at_least_two_where_there_are_two() {
        assert_eq!(job_count(30), 7);
        assert_eq!(job_count(32), 8);
        assert_eq!(job_count(8), 2);
        assert_eq!(job_count(4), 2);
        assert_eq!(job_count(2), 2);
        assert_eq!(job_count(1), 1);
        assert_eq!(job_count(0), 1);
    }

    #[test]
    fn a_timing_test_is_run_showing_its_output_and_another_is_not() {
        let _turn = crate::hostile_home::TURN
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let args = |package, target| {
            exe_command(&exe(package, target, "test"), None)
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let budget = args("pathlamp-core", "search_budget");
        let named = args("pathlamp-layout", "map_compact");
        let ordinary = args("pathlamp-tui", "keys_feed_sequence");
        crate::hostile_home::finish();
        assert_eq!(budget, ["--show-output"]);
        assert_eq!(named, ["--show-output"]);
        assert!(ordinary.is_empty(), "{ordinary:?}");
    }

    fn env_of(command: &Command, name: &str) -> Option<String> {
        command
            .get_envs()
            .find(|(n, _)| *n == name)
            .and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn an_executable_runs_in_its_package_directory_with_the_package_variables() {
        let _turn = crate::hostile_home::TURN
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let temp = Path::new(ROOT).join("tmp");
        let command = exe_command(&exe("pathlamp-core", "search_budget", "test"), Some(&temp));
        crate::hostile_home::finish();
        let dir = format!("{ROOT}/crates/pathlamp-core");
        assert_eq!(
            command.get_program(),
            Path::new(ROOT).join("target/debug/deps/search_budget-0")
        );
        assert_eq!(command.get_current_dir(), Some(Path::new(&dir)));
        assert_eq!(
            env_of(&command, "CARGO_MANIFEST_DIR").as_deref(),
            Some(dir.as_str())
        );
        assert_eq!(
            env_of(&command, "CARGO_PKG_NAME").as_deref(),
            Some("pathlamp-core")
        );
        assert_eq!(
            env_of(&command, "CARGO_CRATE_NAME").as_deref(),
            Some("search_budget")
        );
        assert_eq!(env_of(&command, "TMPDIR").as_deref(), temp.to_str());
        assert!(
            env_of(&command, "XDG_STATE_HOME").is_some(),
            "the hostile home"
        );
        assert!(env_of(&command, "CARGO").is_some());
    }

    /// This test executable, which libtest runs: `--list` passes, an
    /// unknown option fails with a message.
    fn job(name: &str, pass: bool) -> Job {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.arg(if pass { "--list" } else { "--no-such-option" });
        Job {
            name: name.into(),
            command,
        }
    }

    #[test]
    fn every_job_runs_once_and_its_output_is_kept() {
        let parallel = (0..5).map(|i| job(&format!("p{i}"), true)).collect();
        let mut seen = Vec::new();
        let finished = run(parallel, vec![job("a", true)], 3, |f| {
            seen.push(f.name.clone())
        });
        let mut names: Vec<_> = finished.iter().map(|f| f.name.clone()).collect();
        names.sort();
        assert_eq!(names, ["a", "p0", "p1", "p2", "p3", "p4"]);
        assert_eq!(seen.len(), 6);
        assert!(finished.iter().all(|f| f.success));
        assert!(
            finished.iter().all(|f| f.output.contains(": test")),
            "{finished:?}"
        );
    }

    #[test]
    fn the_jobs_that_run_alone_start_after_every_other_has_ended() {
        let parallel = (0..4).map(|i| job(&format!("p{i}"), true)).collect();
        let alone = vec![job("a0", true), job("a1", true)];
        let mut order = Vec::new();
        run(parallel, alone, 4, |f| order.push(f.name.clone()));
        assert_eq!(order[4..], ["a0", "a1"], "{order:?}");
    }

    #[test]
    fn a_failing_job_is_reported_with_its_output_and_the_summary_fails() {
        let finished = run(
            vec![job("good", true), job("bad", false)],
            vec![],
            2,
            |_| {},
        );
        let bad = finished.iter().find(|f| f.name == "bad").unwrap();
        assert!(!bad.success);
        assert!(bad.output.contains("no-such-option"), "{}", bad.output);
        let err = summary(&finished).unwrap_err();
        assert!(err.contains("bad"), "{err}");
        assert!(err.contains("no-such-option"), "{err}");
        assert!(!err.contains("good"), "{err}");
    }

    #[test]
    fn a_job_that_cannot_start_fails() {
        let missing = Job {
            name: "missing".into(),
            command: Command::new(Path::new(ROOT).join("no-such-program")),
        };
        let finished = run(vec![missing], vec![], 1, |_| {});
        assert!(!finished[0].success);
        assert!(summary(&finished).is_err());
    }

    #[test]
    fn the_summary_of_passing_jobs_counts_them() {
        let finished: Vec<_> = (0..3)
            .map(|i| Finished {
                name: format!("t{i}"),
                success: true,
                output: String::new(),
            })
            .collect();
        let ok = summary(&finished).unwrap();
        assert!(ok.contains("3 of 3"), "{ok}");
    }
}
