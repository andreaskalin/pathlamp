//! `xtask red <range>`: checks that every `red:` commit in a git
//! revision range compiles and has failing tests, so the red step of TDD
//! is verified rather than taken on trust.
//!
//! Each red commit is checked out in a temporary detached worktree under
//! `target/`, built into the workspace's own target directory. The
//! worktree is removed afterwards, also when a check fails. The run
//! writes its process id to `target/xtask-red.pid`. A hard kill leaves
//! both behind; the next run reads the pid, clears the leftovers of a
//! process that is gone, and refuses only while that process runs. The
//! steps of `ci` that build, and `stress`, do the same before they build.
//!
//! A check runs the test programs that the files of the commit belong to
//! (see `chosen`), so that only the commit's own tests can make it red.
//! `cargo check` of all targets proves first that the whole workspace
//! compiles. Then the plain programs are built, which a test may start,
//! and in one `cargo test --no-run` the chosen targets by name: cargo
//! unites the features as for the whole workspace, and what else it
//! builds under those names is not run. A doc test of the choice that
//! does not compile refuses the commit.
//!
//! When a red commit's tests fail, what the run printed and any
//! `proptest-regressions` files it wrote are copied to
//! `target/xtask-red-evidence/<short sha>/` before the worktree goes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::chosen::{Change, Choice, Status, choose};
use crate::runner::DOC_TESTS;
use crate::tempguard::{self, PrivateTemp};
use crate::workspace::{
    Package, Target, packages_in, targets_in, touched_packages, workspace_metadata,
};

const USAGE: &str = "usage: xtask red <range> [--allow-none] [--root <dir>]";

struct Args {
    range: String,
    allow_none: bool,
    root: PathBuf,
}

/// Why one red commit is not a proper red step.
enum Verdict {
    Red(Vec<String>),
    Bad(String),
}

pub fn run(args: impl Iterator<Item = String>) -> ExitCode {
    let Some(args) = parse(args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let root = args.root.canonicalize().unwrap_or(args.root.clone());
    let path = worktree_path(&root);
    let pid_file = pid_file_path(&root);
    if let Err(why) = clear_leftovers(&root, &path, &pid_file) {
        eprintln!("xtask: red: {why}");
        return ExitCode::FAILURE;
    }
    let _pid = PidFile::write(pid_file);
    let commits = match red_commits(&root, &args.range) {
        Ok(commits) => commits,
        Err(why) => {
            eprintln!("xtask: red: {why}");
            return ExitCode::FAILURE;
        }
    };
    if commits.is_empty() {
        if args.allow_none {
            println!("xtask: red: no red: commit in {}, allowed", args.range);
            return ExitCode::SUCCESS;
        }
        eprintln!("xtask: red: no red: commit in {}", args.range);
        return ExitCode::FAILURE;
    }
    // For what the tests leave; removed when the run ends.
    let temp = match PrivateTemp::new() {
        Ok(temp) => temp,
        Err(why) => {
            eprintln!("xtask: red: temp directory: {why}");
            return ExitCode::FAILURE;
        }
    };
    let mut bad = 0;
    for (sha, subject) in &commits {
        match check(&root, sha, temp.path()) {
            Verdict::Red(tests) => {
                println!("xtask: red: {sha} {subject}: ok, failing tests:");
                tests.iter().for_each(|t| println!("    {t}"));
            }
            Verdict::Bad(why) => {
                bad += 1;
                println!("xtask: red: {sha} {subject}: FAILED: {why}");
            }
        }
    }
    println!(
        "xtask: red: {} of {} red commits are red",
        commits.len() - bad,
        commits.len()
    );
    if bad == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn parse(mut args: impl Iterator<Item = String>) -> Option<Args> {
    let mut range = None;
    let mut allow_none = false;
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .to_path_buf();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--allow-none" => allow_none = true,
            "--root" => root = PathBuf::from(args.next()?),
            _ if arg.starts_with("--") || range.is_some() => return None,
            _ => range = Some(arg),
        }
    }
    Some(Args {
        range: range?,
        allow_none,
        root,
    })
}

/// `(short hash, subject)` of the `red:` commits in the range, oldest first.
fn red_commits(root: &Path, range: &str) -> Result<Vec<(String, String)>, String> {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "log",
            "--reverse",
            "--abbrev-commit",
            "--format=%h\t%s",
            range,
        ])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git log {range}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, subject)| subject.starts_with("red:"))
        .map(|(sha, subject)| (sha.to_string(), subject.to_string()))
        .collect())
}

/// One fixed path, so the workspace crates keep one package id and
/// the shared target directory is reused instead of rebuilt per run.
fn worktree_path(root: &Path) -> PathBuf {
    root.join("target").join("xtask-red")
}

fn pid_file_path(root: &Path) -> PathBuf {
    root.join("target").join("xtask-red.pid")
}

/// Removes what a killed run left, unless the process that wrote the pid
/// file is still running. A leftover with no readable pid is dead.
fn clear_leftovers(root: &Path, path: &Path, pid_file: &Path) -> Result<(), String> {
    if !path.exists() && !pid_file.exists() {
        return Ok(());
    }
    let pid = std::fs::read_to_string(pid_file)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    if let Some(pid) = pid.filter(|&pid| is_alive(pid)) {
        return Err(format!(
            "{} exists and process {pid} is still running; another run is using it",
            path.display()
        ));
    }
    remove_worktree(root, path);
    let _ = std::fs::remove_file(pid_file);
    Ok(())
}

/// What a step that builds the workspace's code does first. The checkout
/// that a killed run left holds the files its builds were made from, so
/// cargo would take them for fresh; it is removed. `Err` while its run is
/// still alive.
pub fn clear_before_build(root: &Path) -> Result<(), String> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let path = worktree_path(&root);
    if !path.exists() {
        return Ok(());
    }
    clear_leftovers(&root, &path, &pid_file_path(&root))?;
    println!(
        "xtask: removed {}, left by a red run that is gone",
        path.display()
    );
    Ok(())
}

/// Asks `kill -0`, so `xtask` holds no platform-specific code. Where that
/// cannot be run the process is taken to be alive.
fn is_alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .output()
        .map_or(true, |out| out.status.success())
}

fn remove_worktree(root: &Path, path: &Path) {
    let _ = Command::new("git")
        .current_dir(root)
        .args(["worktree", "remove", "--force"])
        .arg(path)
        .output();
    let _ = std::fs::remove_dir_all(path);
    let _ = Command::new("git")
        .current_dir(root)
        .args(["worktree", "prune"])
        .output();
}

/// The run's process id on disk, removed on drop.
struct PidFile(PathBuf);

impl PidFile {
    fn write(path: PathBuf) -> Self {
        let _ = std::fs::write(&path, std::process::id().to_string());
        PidFile(path)
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A detached worktree that is removed on drop.
struct Worktree {
    root: PathBuf,
    path: PathBuf,
}

impl Worktree {
    fn add(root: &Path, sha: &str) -> Result<Self, String> {
        let path = worktree_path(root);
        let out = Command::new("git")
            .current_dir(root)
            .args(["worktree", "add", "--detach", "--force"])
            .arg(&path)
            .arg(sha)
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        let worktree = Worktree {
            root: root.to_path_buf(),
            path,
        };
        if out.status.success() {
            Ok(worktree)
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }
}

impl Drop for Worktree {
    fn drop(&mut self) {
        remove_worktree(&self.root, &self.path);
    }
}

fn check(root: &Path, sha: &str, temp: &Path) -> Verdict {
    let worktree = match Worktree::add(root, sha) {
        Ok(worktree) => worktree,
        Err(why) => return Verdict::Bad(format!("cannot check out: {why}")),
    };
    let (packages, targets, choice) = match chosen_tests(root, &worktree.path, sha) {
        Ok(chosen) => chosen,
        Err(why) => return Verdict::Bad(why),
    };
    let with_docs: Vec<&str> = packages
        .iter()
        .filter(|p| p.has_lib && choice.docs(&p.name))
        .map(|p| p.name.as_str())
        .collect();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |dir| root.join(dir));
    // First, so that a commit that does not compile is refused before a
    // program is built; then the plain programs, which a test may start
    // though they are of another package.
    for args in [
        ["check", "--workspace", "--all-targets"],
        ["build", "--workspace", "--bins"],
    ] {
        let step = cargo_command(&worktree.path, &target, &args).output();
        match step {
            Ok(out) if out.status.success() => {}
            Ok(out) => return does_not_compile(&String::from_utf8_lossy(&out.stderr)),
            Err(e) => return Verdict::Bad(format!("cannot run cargo: {e}")),
        }
    }
    let chosen: Vec<Target> = targets
        .into_iter()
        .filter(|t| t.tested && choice.runs(&t.package, &t.name, &t.kind))
        .collect();
    if chosen.is_empty() && with_docs.is_empty() {
        return nothing_built();
    }
    let mut options = target_args(&chosen);
    // With doc tests alone cargo is still to be kept from building every
    // test program; there is a library, as it has doc tests.
    if options.is_empty() {
        options.push("--lib".into());
    }
    // One command for all, so that cargo unites the features as it does
    // for the whole workspace.
    let mut args = vec![
        "test",
        "--workspace",
        "--no-run",
        "--message-format=json-render-diagnostics",
    ];
    args.extend(options.iter().map(String::as_str));
    let build = cargo_command(&worktree.path, &target, &args);
    let doc = (!with_docs.is_empty()).then(|| {
        let mut args = vec!["test", "--doc", "--no-fail-fast"];
        for &name in &with_docs {
            args.extend(["-p", name]);
        }
        let mut command = cargo_command(&worktree.path, &target, &args);
        tempguard::apply(&mut command, temp);
        command
    });
    // Tests that run cargo themselves build into the same directory.
    let prepare = |command: &mut Command| {
        command.env("CARGO_TARGET_DIR", &target);
        crate::no_incremental(command);
    };
    let finished = match crate::runner::test_workspace(
        build,
        doc,
        // What comes along with a name is built and not run.
        |exe| {
            chosen
                .iter()
                .any(|t| t.package == exe.package && t.name == exe.target && t.kind == exe.kind)
        },
        Some(temp),
        prepare,
        |_| {},
    ) {
        Ok(finished) => finished,
        Err(stderr) => return does_not_compile(&stderr),
    };
    if finished.is_empty() {
        return nothing_built();
    }
    let programs = finished.len() - usize::from(!with_docs.is_empty());
    println!(
        "xtask: red: {sha}: ran {programs} test program{}{}",
        if programs == 1 { "" } else { "s" },
        if with_docs.is_empty() {
            ""
        } else {
            " and the doc tests"
        }
    );
    let died: Vec<&String> = finished.iter().filter_map(|f| f.died.as_ref()).collect();
    for line in &died {
        println!("xtask: red: {sha}: {line}");
    }
    // One that runs no program says nothing of the code.
    if let Some(block) = finished
        .iter()
        .filter(|f| f.name == DOC_TESTS)
        .find_map(|f| broken_doc_test(&f.output))
    {
        return Verdict::Bad(format!("does not compile\n{block}"));
    }
    if finished.iter().all(|f| f.success) {
        let mut names: Vec<&str> = finished.iter().map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        return Verdict::Bad(format!(
            "what was run passes, so this is not a red step: {}",
            names.join(", ")
        ));
    }
    let stdout: String = finished
        .iter()
        .map(|f| format!("--- {} ---\n{}", f.name, f.output))
        .collect();
    let failed = failed_tests(&stdout);
    if failed.is_empty() {
        let why = if died.is_empty() {
            "cargo test failed but no test is reported as failed"
        } else {
            "no test is reported as failed, and a program that dies is no proof of red"
        };
        return Verdict::Bad(why.into());
    }
    match keep_evidence(root, &worktree.path, sha, &stdout) {
        Ok(dir) => println!(
            "xtask: red: {sha}: output and regression files kept in {}",
            dir.display()
        ),
        Err(why) => println!("xtask: red: {sha}: could not keep the output: {why}"),
    }
    Verdict::Red(failed)
}

/// The refusal of a commit, with the last lines of what cargo said.
fn does_not_compile(stderr: &str) -> Verdict {
    let tail: Vec<_> = stderr.lines().rev().take(15).collect();
    let tail: Vec<_> = tail.into_iter().rev().collect();
    Verdict::Bad(format!("does not compile\n{}", tail.join("\n")))
}

fn nothing_built() -> Verdict {
    Verdict::Bad("no test program is built for what it changes, so this is not a red step".into())
}

/// The packages and targets of the checkout of `sha`, and the test
/// programs that the commit's files choose. `Err` says why there is nothing to run.
fn chosen_tests(
    root: &Path,
    checkout: &Path,
    sha: &str,
) -> Result<(Vec<Package>, Vec<Target>, Choice), String> {
    let cannot = |why| format!("cannot tell which tests it changes: {why}");
    let changes = changed_files(root, sha).map_err(cannot)?;
    let metadata = workspace_metadata(checkout).map_err(cannot)?;
    let dir = checkout
        .canonicalize()
        .unwrap_or_else(|_| checkout.to_path_buf());
    let packages = packages_in(&metadata, &dir);
    let files: Vec<String> = changes.iter().map(|change| change.file.clone()).collect();
    if touched_packages(&files, &packages).is_empty() {
        return Err("changes no crate, so no test can fail: this is not a red step".into());
    }
    let targets = targets_in(&metadata, &dir);
    let choice = choose(&changes, &packages, &targets);
    if choice.is_empty() {
        return Err(
            "changes no file that chooses a test, so no test can fail: this is not a red step"
                .into(),
        );
    }
    Ok((packages, targets, choice))
}

/// The options of `cargo test` that name `targets`, each once.
fn target_args(targets: &[Target]) -> Vec<String> {
    let options: BTreeSet<Vec<&str>> = targets
        .iter()
        .map(|target| match target.kind.as_str() {
            "test" => vec!["--test", &target.name],
            "bin" => vec!["--bin", &target.name],
            "example" => vec!["--example", &target.name],
            "bench" => vec!["--bench", &target.name],
            _ => vec!["--lib"],
        })
        .collect();
    options.into_iter().flatten().map(String::from).collect()
}

/// The cargo command for one step of a check, run in `dir`.
fn cargo_command(dir: &Path, target: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(crate::cargo_program());
    command
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", target)
        .args(args);
    crate::no_incremental(&mut command);
    crate::hostile_home::apply(&mut command);
    command
}

/// Copies what the failing run printed, and the `proptest-regressions`
/// files it wrote or changed, to `target/xtask-red-evidence/<sha>/`,
/// before the worktree is removed.
fn keep_evidence(root: &Path, worktree: &Path, sha: &str, output: &str) -> Result<PathBuf, String> {
    let dir = root.join("target").join("xtask-red-evidence").join(sha);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("output.txt"), output).map_err(|e| e.to_string())?;
    let status = Command::new("git")
        .current_dir(worktree)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    for line in String::from_utf8_lossy(&status.stdout).lines() {
        let Some(file) = line.get(3..) else { continue };
        if !file.contains("proptest-regressions/") {
            continue;
        }
        let to = dir.join(file);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(worktree.join(file), &to).map_err(|e| format!("{file}: {e}"))?;
    }
    Ok(dir)
}

/// The files the commit changes, relative to the repository root. Without
/// rename detection, so a move is a deletion and an addition.
fn changed_files(root: &Path, sha: &str) -> Result<Vec<Change>, String> {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "diff-tree",
            "--no-commit-id",
            "--name-status",
            "--no-renames",
            "-r",
            "--root",
            "-z",
        ])
        .arg(sha)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    // With `-z`: the status and the path, each ended by NUL.
    let text = String::from_utf8_lossy(&out.stdout);
    let mut fields = text.split_terminator('\0');
    let mut changes = Vec::new();
    while let (Some(status), Some(file)) = (fields.next(), fields.next()) {
        changes.push(Change {
            file: file.to_string(),
            status: match status {
                "A" => Status::Added,
                "D" => Status::Deleted,
                _ => Status::Changed,
            },
        });
    }
    Ok(changes)
}

/// What the doc tests printed about the first one that does not compile.
fn broken_doc_test(output: &str) -> Option<&str> {
    // What rustdoc says of it, at the end of the test's block.
    const SAID: &str = "Couldn't compile the test.";
    let end = output.find(SAID)?;
    let start = output[..end].rfind("\n---- ").map_or(0, |at| at + 1);
    Some(&output[start..end + SAID.len()])
}

/// Names from the `test <name> ... FAILED` lines of libtest output.
fn failed_tests(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            line.strip_prefix("test ")?
                .strip_suffix(" ... FAILED")
                .map(String::from)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_builds_and_tests_without_incremental_compilation() {
        let command = cargo_command(Path::new("."), Path::new("target"), &["test"]);
        crate::hostile_home::finish_in_turn();
        let value = command
            .get_envs()
            .find(|(k, _)| *k == "CARGO_INCREMENTAL")
            .and_then(|(_, v)| v);
        assert_eq!(value, Some(std::ffi::OsStr::new("0")));
    }

    #[test]
    fn cargo_is_given_the_name_of_each_target_once() {
        let targets = [
            ("a", "a", "lib"),
            ("b", "b", "proc-macro"),
            ("a", "one", "test"),
            ("b", "one", "test"),
            ("a", "tool", "bin"),
            ("a", "shown", "example"),
            ("a", "timed", "bench"),
        ]
        .map(|(package, name, kind)| Target {
            package: package.into(),
            name: name.into(),
            kind: kind.into(),
            src: PathBuf::new(),
            tested: true,
        });
        assert_eq!(
            target_args(&targets).join(" "),
            "--bench timed --bin tool --example shown --lib --test one"
        );
    }

    #[test]
    fn the_block_of_a_doc_test_that_does_not_compile_is_picked_out() {
        let failed = "---- a.rs - b (line 6) stdout ----\nTest executable failed.\n\n";
        let broken = "---- a.rs - a (line 1) stdout ----\nerror[E0425]: no\n\
                      Couldn't compile the test.";
        let output = format!("failures:\n\n{failed}{broken}\n\nfailures:\n");
        assert_eq!(broken_doc_test(&output), Some(broken));
        assert_eq!(broken_doc_test(failed), None);
    }
}
