//! `xtask red <range>`: checks that every `red:` commit in a git
//! revision range compiles and has failing tests, so the red step of TDD
//! is verified rather than taken on trust.
//!
//! Each red commit is checked out in a temporary detached worktree under
//! `target/`, built into the workspace's own target directory. The
//! worktree is removed afterwards, also when a check fails. A hard kill
//! leaves it behind; the next run then refuses to start until
//! `git worktree remove --force target/xtask-red` and
//! `git worktree prune` clear it.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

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
    if path.exists() {
        eprintln!(
            "xtask: red: {} exists; another run may be using it. If not, remove it with \
             `git worktree remove --force {}` and `git worktree prune`",
            path.display(),
            path.display()
        );
        return ExitCode::FAILURE;
    }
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
        let _ = Command::new("git")
            .current_dir(&self.root)
            .args(["worktree", "remove", "--force"])
            .arg(&self.path)
            .output();
        let _ = std::fs::remove_dir_all(&self.path);
        let _ = Command::new("git")
            .current_dir(&self.root)
            .args(["worktree", "prune"])
            .output();
    }
}

fn check(root: &Path, sha: &str) -> Verdict {
    let worktree = match Worktree::add(root, sha) {
        Ok(worktree) => worktree,
        Err(why) => return Verdict::Bad(format!("cannot check out: {why}")),
    };
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |dir| root.join(dir));
    let cargo = |args: &[&str]| -> Option<Output> {
        Command::new(crate::cargo_program())
            .current_dir(&worktree.path)
            .env("CARGO_TARGET_DIR", &target)
            .args(args)
            .output()
            .ok()
    };
    match cargo(&["test", "--workspace", "--no-run"]) {
        Some(out) if out.status.success() => {}
        Some(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<_> = stderr.lines().rev().take(15).collect();
            let tail: Vec<_> = tail.into_iter().rev().collect();
            return Verdict::Bad(format!("does not compile\n{}", tail.join("\n")));
        }
        None => return Verdict::Bad("does not compile: cannot run cargo".into()),
    }
    let Some(out) = cargo(&["test", "--workspace", "--no-fail-fast"]) else {
        return Verdict::Bad("cannot run cargo test".into());
    };
    if out.status.success() {
        return Verdict::Bad("the tests pass, so this is not a red step".into());
    }
    let failed = failed_tests(&String::from_utf8_lossy(&out.stdout));
    if failed.is_empty() {
        Verdict::Bad("cargo test failed but no test is reported as failed".into())
    } else {
        Verdict::Red(failed)
    }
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
