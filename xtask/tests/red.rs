//! Runs the built xtask binary's `red` task against throwaway git
//! repositories that hold a tiny scratch crate.

use std::fs;
use std::process::{Command, Output};

const BASE: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
const FAILING: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\n#[test]\nfn adds_one_and_one() {\n    assert_eq!(add(1, 1), 3);\n}\n";
const PASSING: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\n#[test]\nfn adds_two_and_two() {\n    assert_eq!(add(2, 2), 4);\n}\n";
const FIXED: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\n#[test]\nfn adds_one_and_one() {\n    assert_eq!(add(1, 1), 2);\n}\n";
const BROKEN: &str = "pub fn add(a: i32, b: i32) -> i32 {\n";

struct Repo(tempfile::TempDir);

impl Repo {
    fn new() -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-red-repo-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        fs::write(dir.join(".gitignore"), "target\nbuild\n").unwrap();
        let repo = Repo(tmp);
        repo.git(&["init", "-q"]);
        repo.commit("base", BASE);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(self.0.path())
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// Commits `lib_rs` as the crate's source; returns the short hash.
    fn commit(&self, subject: &str, lib_rs: &str) -> String {
        fs::write(self.0.path().join("src/lib.rs"), lib_rs).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
        self.git(&["rev-parse", "--short", "HEAD"])
            .trim()
            .to_string()
    }

    fn red(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("red")
            .args(args)
            .arg("--root")
            .arg(self.0.path())
            .current_dir(self.0.path())
            // Scratch crates of every test have the same package id, so each
            // repository builds into its own directory.
            .env("CARGO_TARGET_DIR", self.0.path().join("build"))
            .env("CARGO_INCREMENTAL", "0")
            .output()
            .unwrap()
    }

    /// What a developer would see: status and the worktree list.
    fn snapshot(&self) -> (String, String) {
        (
            self.git(&["status", "--porcelain"]),
            self.git(&["worktree", "list"]),
        )
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn red_commit_with_failing_test_passes_and_names_the_test() {
    let repo = Repo::new();
    repo.commit("red: adding", FAILING);
    repo.commit("core: fix adding", FIXED);
    let out = repo.red(&["HEAD~2..HEAD"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("adds_one_and_one"), "{}", text(&out));
}

#[test]
fn red_commit_whose_tests_pass_fails_and_names_the_commit() {
    let repo = Repo::new();
    let hash = repo.commit("red: not really red", PASSING);
    let out = repo.red(&["HEAD~1..HEAD"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains(&hash), "{}", text(&out));
}

#[test]
fn red_commit_that_does_not_compile_fails_and_says_so() {
    let repo = Repo::new();
    repo.commit("red: broken", BROKEN);
    let out = repo.red(&["HEAD~1..HEAD"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("does not compile"), "{}", text(&out));
}

#[test]
fn range_without_red_commit_fails_unless_allowed_none() {
    let repo = Repo::new();
    repo.commit("core: plain change", PASSING);
    let out = repo.red(&["HEAD~1..HEAD"]);
    assert!(!out.status.success(), "{}", text(&out));
    let out = repo.red(&["HEAD~1..HEAD", "--allow-none"]);
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn every_bad_red_commit_is_reported() {
    let repo = Repo::new();
    let passing = repo.commit("red: passes", PASSING);
    let broken = repo.commit("red: broken", BROKEN);
    let out = repo.red(&["HEAD~2..HEAD"]);
    assert!(!out.status.success(), "{}", text(&out));
    let report = text(&out);
    assert!(report.contains(&passing), "{report}");
    assert!(report.contains(&broken), "{report}");
}

#[test]
fn working_tree_and_worktree_list_are_unchanged() {
    let repo = Repo::new();
    repo.commit("red: adding", FAILING);
    repo.commit("red: not really red", PASSING);
    let before = repo.snapshot();
    assert!(!repo.red(&["HEAD~2..HEAD"]).status.success());
    assert_eq!(repo.snapshot(), before, "after a failing run");
    assert!(repo.red(&["HEAD~2..HEAD~1"]).status.success());
    assert_eq!(repo.snapshot(), before, "after a passing run");
}

#[test]
fn usage_lists_red() {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask")).output().unwrap();
    assert!(!out.status.success());
    assert!(text(&out).contains("xtask red"), "{}", text(&out));
}

/// A pid that names no running process: a child that has been reaped.
fn dead_pid() -> u32 {
    let mut child = Command::new("true").spawn().unwrap();
    child.wait().unwrap();
    child.id()
}

/// Leaves what a killed run leaves: a real worktree entry and a pid file.
fn leave_worktree(repo: &Repo, pid: Option<u32>) {
    repo.git(&["worktree", "add", "--detach", "target/xtask-red", "HEAD"]);
    if let Some(pid) = pid {
        fs::write(repo.0.path().join("target/xtask-red.pid"), pid.to_string()).unwrap();
    }
}

fn leaves_nothing(repo: &Repo, before: &(String, String)) {
    assert!(!repo.0.path().join("target/xtask-red").exists());
    assert!(!repo.0.path().join("target/xtask-red.pid").exists());
    assert_eq!(&repo.snapshot(), before);
}

#[test]
fn leftover_of_a_dead_run_is_cleared_and_the_range_is_checked() {
    let repo = Repo::new();
    repo.commit("red: adding", FAILING);
    let before = repo.snapshot();
    leave_worktree(&repo, Some(dead_pid()));
    let out = repo.red(&["HEAD~1..HEAD"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("adds_one_and_one"), "{}", text(&out));
    leaves_nothing(&repo, &before);
}

#[test]
fn leftover_without_a_pid_file_is_cleared_and_the_range_is_checked() {
    let repo = Repo::new();
    repo.commit("red: adding", FAILING);
    let before = repo.snapshot();
    leave_worktree(&repo, None);
    let out = repo.red(&["HEAD~1..HEAD"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("adds_one_and_one"), "{}", text(&out));
    leaves_nothing(&repo, &before);
}

#[test]
fn leftover_of_a_live_run_is_refused_naming_the_process_and_left_alone() {
    let repo = Repo::new();
    repo.commit("red: adding", FAILING);
    leave_worktree(&repo, None);
    let mut live = Command::new("sleep").arg("60").spawn().unwrap();
    let pid_file = repo.0.path().join("target/xtask-red.pid");
    fs::write(&pid_file, live.id().to_string()).unwrap();
    fs::write(repo.0.path().join("target/xtask-red/keep"), "mine").unwrap();
    let out = repo.red(&["HEAD~1..HEAD"]);
    let _ = live.kill();
    let _ = live.wait();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains(&live.id().to_string()),
        "{}",
        text(&out)
    );
    let path = repo.0.path().join("target/xtask-red");
    assert_eq!(fs::read_to_string(path.join("keep")).unwrap(), "mine");
    assert_eq!(fs::read_to_string(pid_file).unwrap(), live.id().to_string());
    assert!(repo.git(&["worktree", "list"]).contains("xtask-red"));
}

#[test]
fn passing_and_failing_runs_leave_no_worktree_and_no_pid_file() {
    let repo = Repo::new();
    repo.commit("red: adding", FAILING);
    repo.commit("red: not really red", PASSING);
    let before = repo.snapshot();
    assert!(!repo.red(&["HEAD~2..HEAD"]).status.success());
    leaves_nothing(&repo, &before);
    assert!(repo.red(&["HEAD~2..HEAD~1"]).status.success());
    leaves_nothing(&repo, &before);
}

const FAILING_WITH_EVIDENCE: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\n#[test]\nfn leaves_its_case_behind() {\n    std::fs::create_dir_all(\"proptest-regressions\").unwrap();\n    std::fs::write(\"proptest-regressions/lib.txt\", \"cc 1234 # shrinks to x = 7\\n\").unwrap();\n    panic!(\"minimal failing input: x = 7\");\n}\n";

#[test]
fn a_failing_tests_output_and_regression_files_are_kept_and_named() {
    let repo = Repo::new();
    let hash = repo.commit("red: leaves a case", FAILING_WITH_EVIDENCE);
    let out = repo.red(&["HEAD~1..HEAD"]);
    assert!(out.status.success(), "{}", text(&out));
    let kept = repo.0.path().join("target/xtask-red-evidence").join(&hash);
    assert!(
        text(&out).contains(kept.to_str().unwrap()),
        "{}",
        text(&out)
    );
    let output = fs::read_to_string(kept.join("output.txt")).unwrap();
    assert!(output.contains("minimal failing input: x = 7"), "{output}");
    let case = fs::read_to_string(kept.join("proptest-regressions/lib.txt")).unwrap();
    assert!(case.contains("shrinks to x = 7"), "{case}");
    assert!(!repo.0.path().join("target/xtask-red").exists());
}

/// A throwaway workspace of three crates: `a` and `b` (libraries) and
/// `c` (only a binary, so it has no doc tests). `b` has a test that
/// always fails, so a run of every test would always find a failure.
struct Workspace(tempfile::TempDir);

const ADD: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
const ALWAYS_FAILS: &str = "#[test]\nfn b_always_fails() {\n    assert_eq!(1, 2);\n}\n";
const A_FAILS: &str = "#[test]\nfn a_fails() {\n    assert_eq!(1, 2);\n}\n";
const A_PASSES: &str = "#[test]\nfn a_passes() {\n    assert_eq!(2, 2);\n}\n";
const C_MAIN: &str = "fn main() {}\n\n#[test]\nfn c_fails() {\n    assert_eq!(1, 2);\n}\n";

impl Workspace {
    fn new() -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-red-ws-")
            .tempdir()
            .unwrap();
        let ws = Workspace(tmp);
        ws.git(&["init", "-q"]);
        let manifest = |name: &str| {
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
        };
        ws.write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/a\", \"crates/b\", \"crates/c\"]\nresolver = \"3\"\n",
        );
        ws.write(".gitignore", "target\nbuild\n");
        ws.write("crates/a/Cargo.toml", &manifest("a"));
        ws.write("crates/a/src/lib.rs", ADD);
        ws.write("crates/b/Cargo.toml", &manifest("b"));
        ws.write("crates/b/src/lib.rs", &format!("{ADD}\n{ALWAYS_FAILS}"));
        ws.write("crates/c/Cargo.toml", &manifest("c"));
        ws.write("crates/c/src/main.rs", "fn main() {}\n");
        ws.commit("base");
        ws
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(self.0.path())
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn commit(&self, subject: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", subject]);
    }

    fn red(&self, range: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["red", range, "--root"])
            .arg(self.0.path())
            .current_dir(self.0.path())
            .env("CARGO_TARGET_DIR", self.0.path().join("build"))
            .env("CARGO_INCREMENTAL", "0")
            .output()
            .unwrap()
    }
}

#[test]
fn only_the_touched_crates_tests_are_run_and_named() {
    let ws = Workspace::new();
    ws.write("crates/a/src/lib.rs", &format!("{ADD}\n{A_FAILS}"));
    ws.commit("red: a fails");
    let out = ws.red("HEAD~1..HEAD");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("a_fails"), "{}", text(&out));
    assert!(!text(&out).contains("b_always_fails"), "{}", text(&out));
}

#[test]
fn a_failing_test_in_an_untouched_crate_does_not_make_a_red_commit() {
    let ws = Workspace::new();
    ws.write("crates/a/src/lib.rs", &format!("{ADD}\n{A_PASSES}"));
    ws.commit("red: a passes, b fails");
    let out = ws.red("HEAD~1..HEAD");
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("not a red step"), "{}", text(&out));
    assert!(text(&out).contains("a"), "{}", text(&out));
}

#[test]
fn a_commit_that_changes_only_a_crates_tests_directory_runs_that_crate() {
    let ws = Workspace::new();
    ws.write("crates/a/tests/t.rs", A_FAILS);
    ws.commit("red: integration test of a");
    let out = ws.red("HEAD~1..HEAD");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("a_fails"), "{}", text(&out));
}

#[test]
fn a_binary_only_crate_is_run_without_doc_tests() {
    let ws = Workspace::new();
    ws.write("crates/c/src/main.rs", C_MAIN);
    ws.commit("red: c fails");
    let out = ws.red("HEAD~1..HEAD");
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("c_fails"), "{}", text(&out));
}

#[test]
fn a_commit_that_changes_no_crate_is_not_a_red_step() {
    let ws = Workspace::new();
    ws.write("notes.md", "nothing a test can see\n");
    ws.commit("red: only a note");
    let out = ws.red("HEAD~1..HEAD");
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("changes no crate"), "{}", text(&out));
}
