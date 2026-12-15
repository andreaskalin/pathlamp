//! `xtask red <range>`: checks that every `red:` commit in a git
//! revision range compiles and has failing tests, so the red step of TDD
//! is verified rather than taken on trust.
//!
//! Each red commit is checked out in a temporary detached worktree under
//! `target/`, built into the workspace's own target directory. The
//! worktree is removed afterwards, also when a check fails. The run
//! writes its process id to `target/xtask-red.pid`. A hard kill leaves
//! both behind; the next run reads the pid, clears the leftovers of a
//! process that is gone, and refuses only while that process runs.
//!
//! When a red commit's tests fail, what the run printed and any
//! `proptest-regressions` files it wrote are copied to
//! `target/xtask-red-evidence/<short sha>/` before the worktree goes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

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
    let mut bad = 0;
    for (sha, subject) in &commits {
        match check(&root, sha) {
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

fn check(root: &Path, sha: &str) -> Verdict {
    let worktree = match Worktree::add(root, sha) {
        Ok(worktree) => worktree,
        Err(why) => return Verdict::Bad(format!("cannot check out: {why}")),
    };
    let touched = match changed_files(root, sha)
        .and_then(|files| workspace_packages(&worktree.path).map(|all| (files, all)))
    {
        Ok((files, all)) => {
            let names = touched_packages(&files, &all);
            let docs: Vec<String> = all
                .iter()
                .filter(|p| p.has_lib && names.contains(&p.name))
                .map(|p| p.name.clone())
                .collect();
            (names, docs)
        }
        Err(why) => return Verdict::Bad(format!("cannot tell which crates it changes: {why}")),
    };
    let (touched, with_docs) = touched;
    if touched.is_empty() {
        return Verdict::Bad(
            "changes no crate, so no test can fail: this is not a red step".into(),
        );
    }
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |dir| root.join(dir));
    let build = cargo_command(
        &worktree.path,
        &target,
        &[
            "test",
            "--workspace",
            "--no-run",
            "--message-format=json-render-diagnostics",
        ],
    );
    let doc = (!with_docs.is_empty()).then(|| {
        let mut args = vec!["test", "--doc"];
        for name in &with_docs {
            args.extend(["-p", name]);
        }
        cargo_command(&worktree.path, &target, &args)
    });
    // Tests that run cargo themselves build into the same directory.
    let prepare = |command: &mut Command| {
        command.env("CARGO_TARGET_DIR", &target);
        crate::no_incremental(command);
    };
    let finished =
        match crate::runner::test_workspace(build, doc, Some(&touched), None, prepare, |_| {}) {
            Ok(finished) => finished,
            Err(stderr) => {
                let tail: Vec<_> = stderr.lines().rev().take(15).collect();
                let tail: Vec<_> = tail.into_iter().rev().collect();
                return Verdict::Bad(format!("does not compile\n{}", tail.join("\n")));
            }
        };
    if finished.iter().all(|f| f.success) {
        return Verdict::Bad(format!(
            "the tests of {} pass, so this is not a red step",
            touched.join(", ")
        ));
    }
    let stdout: String = finished
        .iter()
        .map(|f| format!("--- {} ---\n{}", f.name, f.output))
        .collect();
    let failed = failed_tests(&stdout);
    if failed.is_empty() {
        return Verdict::Bad("cargo test failed but no test is reported as failed".into());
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

/// A workspace package: where its files are, and whether it has a
/// library, which is what has doc tests.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Package {
    name: String,
    /// Relative to the workspace root; empty for a root package.
    dir: PathBuf,
    has_lib: bool,
}

/// The packages in `cargo metadata --no-deps` output, their directories
/// relative to `root`.
fn packages_in(metadata: &str, root: &Path) -> Vec<Package> {
    let Ok(metadata) = serde_json::from_str::<serde_json::Value>(metadata) else {
        return Vec::new();
    };
    let Some(packages) = metadata["packages"].as_array() else {
        return Vec::new();
    };
    packages
        .iter()
        .filter_map(|package| {
            let manifest = Path::new(package["manifest_path"].as_str()?);
            let dir = manifest.parent()?.strip_prefix(root).ok()?.to_path_buf();
            let has_lib = package["targets"].as_array()?.iter().any(|target| {
                target["kind"].as_array().is_some_and(|kinds| {
                    kinds
                        .iter()
                        .any(|k| matches!(k.as_str(), Some("lib" | "rlib" | "proc-macro")))
                })
            });
            Some(Package {
                name: package["name"].as_str()?.to_string(),
                dir,
                has_lib,
            })
        })
        .collect()
}

/// Names of the packages that own the `changed` files (paths relative to
/// the workspace root), each file going to the package whose directory
/// is the longest prefix of it. Sorted; files of no package count for
/// nothing.
fn touched_packages(changed: &[String], packages: &[Package]) -> Vec<String> {
    let names: BTreeSet<&str> = changed
        .iter()
        .filter_map(|file| {
            packages
                .iter()
                .filter(|package| Path::new(file).starts_with(&package.dir))
                .max_by_key(|package| package.dir.components().count())
        })
        .map(|package| package.name.as_str())
        .collect();
    names.into_iter().map(String::from).collect()
}

/// The workspace's packages at the checkout in `dir`, whose root is `dir`.
fn workspace_packages(dir: &Path) -> Result<Vec<Package>, String> {
    let out = Command::new(crate::cargo_program())
        .current_dir(dir)
        .args(["metadata", "--no-deps", "--format-version=1"])
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let root = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    Ok(packages_in(&String::from_utf8_lossy(&out.stdout), &root))
}

/// The files the commit changes, relative to the repository root.
fn changed_files(root: &Path, sha: &str) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["diff-tree", "--no-commit-id", "--name-only", "-r", "--root"])
        .arg(sha)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(String::from)
        .collect())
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

    fn package(name: &str, dir: &str, has_lib: bool) -> Package {
        Package {
            name: name.into(),
            dir: dir.into(),
            has_lib,
        }
    }

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn a_changed_file_belongs_to_the_package_whose_directory_holds_it() {
        let packages = [
            package("a", "crates/a", true),
            package("b", "crates/b", true),
        ];
        let changed = files(&["crates/b/src/lib.rs", "crates/a/tests/t.rs"]);
        assert_eq!(touched_packages(&changed, &packages), ["a", "b"]);
    }

    #[test]
    fn the_longest_directory_wins_and_a_name_prefix_is_not_a_directory() {
        let packages = [
            package("outer", "crates/x", true),
            package("inner", "crates/x/y", true),
            package("other", "crates/xy", true),
        ];
        let changed = files(&["crates/x/y/src/lib.rs", "crates/xy/src/lib.rs"]);
        assert_eq!(touched_packages(&changed, &packages), ["inner", "other"]);
    }

    #[test]
    fn files_of_no_package_touch_nothing() {
        let packages = [package("a", "crates/a", true)];
        let changed = files(&["docs/x.md", "Cargo.lock", "plan/p.md"]);
        assert!(touched_packages(&changed, &packages).is_empty());
    }

    #[test]
    fn a_root_package_owns_what_no_other_package_does() {
        let packages = [package("scratch", "", true), package("a", "crates/a", true)];
        let changed = files(&["src/lib.rs", "crates/a/src/lib.rs"]);
        assert_eq!(touched_packages(&changed, &packages), ["a", "scratch"]);
    }

    #[test]
    fn packages_come_from_metadata_with_relative_directories_and_their_libraries() {
        let metadata = serde_json::json!({"packages": [
            {"name": "lib", "manifest_path": "/w/crates/lib/Cargo.toml",
             "targets": [{"kind": ["lib"]}, {"kind": ["test"]}]},
            {"name": "macros", "manifest_path": "/w/crates/macros/Cargo.toml",
             "targets": [{"kind": ["proc-macro"]}]},
            {"name": "tool", "manifest_path": "/w/tool/Cargo.toml",
             "targets": [{"kind": ["bin"]}]},
            {"name": "root", "manifest_path": "/w/Cargo.toml",
             "targets": [{"kind": ["rlib"]}]},
        ]})
        .to_string();
        let packages = packages_in(&metadata, Path::new("/w"));
        assert_eq!(
            packages,
            [
                package("lib", "crates/lib", true),
                package("macros", "crates/macros", true),
                package("tool", "tool", false),
                package("root", "", true),
            ]
        );
    }
}
