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
            // What a dying program has printed does not depend on the
            // machine.
            .env("RUST_TEST_THREADS", "4")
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

// A red run that was killed (red-killed-leaves-builds). These fixtures
// build into `target`, as the real workspace does, so that the checkout
// and the worktree share their builds.

/// The library of the pair below: one value, which a commit can change.
fn value_is(n: u32) -> String {
    format!("pub fn value() -> u32 {{\n    {n}\n}}\n")
}

/// The binary of the pair, without tests.
const NO_TESTS: &str = "fn main() {}\n";

/// A test that holds a red run in place: where the marker variable is
/// set it writes its process id there and sleeps, so that the run can be
/// killed when everything is built. The sleep is bounded.
const WAITS: &str = r#"
#[test]
fn waits_to_be_killed() {
    let _ = a::value();
    if let Some(marker) = std::env::var_os("RED_KILLED_MARKER") {
        let marker = std::path::PathBuf::from(marker);
        let half = marker.with_extension("half");
        std::fs::write(&half, std::process::id().to_string()).unwrap();
        std::fs::rename(&half, &marker).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
"#;

/// The binary with one test, `name`, that the value is `n`, and the
/// test that waits.
fn expects(name: &str, n: u32) -> String {
    format!(
        "fn main() {{}}\n\n#[test]\nfn {name}() {{\n    assert_eq!(a::value(), {n});\n}}\n{WAITS}"
    )
}

/// Ends the processes of a red run that was to be killed, whatever
/// happens to the test.
struct Held {
    run: std::process::Child,
    test: Option<String>,
}

impl Held {
    /// SIGKILL to the run, then to the test it was running.
    fn kill(&mut self) {
        let _ = self.run.kill();
        let _ = self.run.wait();
        if let Some(pid) = self.test.take() {
            let _ = Command::new("kill").args(["-9", &pid]).status();
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.kill();
    }
}

impl Workspace {
    /// Two crates: `a`, a library with `value()`, and `c`, a binary that
    /// uses it. It has a lock file, which the test step asks for.
    fn pair(value: u32) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-pair-")
            .tempdir()
            .unwrap();
        let ws = Workspace(tmp);
        ws.git(&["init", "-q"]);
        let manifest = |name: &str| {
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
        };
        ws.write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/a\", \"crates/c\"]\nresolver = \"3\"\n",
        );
        ws.write(".gitignore", "target\n");
        ws.write("crates/a/Cargo.toml", &manifest("a"));
        ws.write("crates/a/src/lib.rs", &value_is(value));
        ws.write(
            "crates/c/Cargo.toml",
            &format!(
                "{}\n[dependencies]\na = {{ path = \"../a\" }}\n",
                manifest("c")
            ),
        );
        ws.write("crates/c/src/main.rs", NO_TESTS);
        let locked = Command::new(env!("CARGO"))
            .args(["generate-lockfile", "--offline"])
            .current_dir(ws.0.path())
            .output()
            .unwrap();
        assert!(locked.status.success(), "{}", text(&locked));
        ws.commit("base");
        ws
    }

    /// An xtask command on this workspace, its temp directory inside it.
    fn xtask(&self, args: &[&str]) -> Command {
        let temp = self.0.path().join("target/temp-of-the-test");
        fs::create_dir_all(&temp).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        command
            .args(args)
            .arg("--root")
            .arg(self.0.path())
            .current_dir(self.0.path())
            .env("CARGO_TARGET_DIR", self.0.path().join("target"))
            .env("CARGO_INCREMENTAL", "0")
            .env("TMPDIR", temp);
        command
    }

    fn run_xtask(&self, args: &[&str]) -> Output {
        self.xtask(args).output().unwrap()
    }

    /// Runs `red` on the last commit and kills it with SIGKILL once it
    /// has built that commit and is running its tests.
    fn kill_a_red_run(&self) {
        let marker = self.0.path().join("target/red-killed-marker");
        fs::create_dir_all(marker.parent().unwrap()).unwrap();
        let log = self.0.path().join("target/red-killed-log");
        let run = self
            .xtask(&["red", "HEAD~1..HEAD"])
            .env("RED_KILLED_MARKER", &marker)
            .stdout(fs::File::create(&log).unwrap())
            .stderr(fs::File::options().append(true).open(&log).unwrap())
            .spawn()
            .unwrap();
        let mut held = Held { run, test: None };
        let start = std::time::Instant::now();
        while held.test.is_none() {
            held.test = fs::read_to_string(&marker).ok();
            assert!(
                held.run.try_wait().unwrap().is_none() || held.test.is_some(),
                "the red run ended before its tests waited:\n{}",
                fs::read_to_string(&log).unwrap()
            );
            assert!(
                start.elapsed() < std::time::Duration::from_secs(120),
                "the red run did not reach its tests"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        held.kill();
        assert!(self.0.path().join("target/xtask-red").exists());
        assert!(self.0.path().join("target/xtask-red.pid").exists());
    }

    /// What a run that was killed leaves, made by hand, with nothing built.
    fn leave_checkout(&self, pid: Option<u32>) {
        self.git(&["worktree", "add", "--detach", "target/xtask-red", "HEAD"]);
        if let Some(pid) = pid {
            fs::write(self.0.path().join("target/xtask-red.pid"), pid.to_string()).unwrap();
        }
    }

    /// The checkout and the pid file are gone, and git knows of no
    /// second worktree.
    fn assert_no_leftover(&self) {
        assert!(!self.0.path().join("target/xtask-red").exists());
        assert!(!self.0.path().join("target/xtask-red.pid").exists());
        let worktrees = self.git(&["worktree", "list"]);
        assert!(!worktrees.contains("xtask-red"), "{worktrees}");
    }
}

/// The lines that speak of the checkout.
fn lines_on_the_checkout(out: &Output) -> Vec<String> {
    text(out)
        .lines()
        .filter(|line| line.contains("xtask-red"))
        .map(String::from)
        .collect()
}

fn assert_says_it_removed_the_checkout(out: &Output) {
    let lines = lines_on_the_checkout(out);
    assert_eq!(lines.len(), 1, "{lines:?}\n{}", text(out));
    assert!(lines[0].to_lowercase().contains("remov"), "{lines:?}");
}

#[test]
fn after_a_killed_red_run_the_test_step_passes_code_that_is_right_in_the_worktree() {
    let ws = Workspace::pair(1);
    ws.write("crates/c/src/main.rs", &expects("the_value_is_two", 2));
    ws.commit("red: the value is two");
    ws.kill_a_red_run();
    ws.write("crates/a/src/lib.rs", &value_is(2));
    ws.commit("core: two");

    let out = ws.run_xtask(&["test"]);
    assert!(
        text(&out).contains("test the_value_is_two ... ok"),
        "{}",
        text(&out)
    );
    assert!(out.status.success(), "{}", text(&out));
    ws.assert_no_leftover();
}

#[test]
fn after_a_killed_red_run_the_test_step_fails_code_that_is_wrong_in_the_worktree() {
    let ws = Workspace::pair(1);
    ws.write("crates/c/src/main.rs", &expects("the_value_is_one", 1));
    ws.commit("red: the value is one");
    ws.kill_a_red_run();
    ws.write("crates/a/src/lib.rs", &value_is(2));
    ws.commit("core: two");

    let out = ws.run_xtask(&["test"]);
    assert!(
        text(&out).contains("test the_value_is_one ... FAILED"),
        "{}",
        text(&out)
    );
    assert!(!out.status.success(), "{}", text(&out));
    ws.assert_no_leftover();
}

#[test]
fn the_test_step_removes_the_checkout_of_a_dead_run_and_says_so_in_one_line() {
    for pid in [Some(dead_pid()), None] {
        let ws = Workspace::pair(1);
        ws.leave_checkout(pid);
        let out = ws.run_xtask(&["test"]);
        assert!(out.status.success(), "{}", text(&out));
        assert_says_it_removed_the_checkout(&out);
        ws.assert_no_leftover();
    }
}

#[test]
fn the_clippy_step_removes_the_checkout_of_a_dead_run_and_says_so() {
    let ws = Workspace::pair(1);
    ws.leave_checkout(Some(dead_pid()));
    let out = ws.run_xtask(&["clippy"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_says_it_removed_the_checkout(&out);
    ws.assert_no_leftover();
}

#[test]
fn ci_removes_the_checkout_of_a_dead_run_and_says_so_once() {
    let ws = Workspace::pair(1);
    ws.leave_checkout(Some(dead_pid()));
    // The fixture has no licence files, so `ci` need not get to its end.
    let out = ws.run_xtask(&["ci", "--deny-checks", "bans"]);
    assert!(text(&out).contains("xtask: test"), "{}", text(&out));
    assert_says_it_removed_the_checkout(&out);
    ws.assert_no_leftover();
}

#[test]
fn ci_stops_while_a_red_run_is_alive_and_names_its_process() {
    let ws = Workspace::pair(1);
    ws.leave_checkout(None);
    let mut live = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = live.id().to_string();
    let pid_file = ws.0.path().join("target/xtask-red.pid");
    fs::write(&pid_file, &pid).unwrap();
    let out = ws.run_xtask(&["ci", "--deny-checks", "bans"]);
    let _ = live.kill();
    let _ = live.wait();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        lines_on_the_checkout(&out)
            .iter()
            .any(|line| line.contains(&pid)),
        "no line names process {pid}:\n{}",
        text(&out)
    );
    assert!(!text(&out).contains("xtask: test"), "{}", text(&out));
    assert!(ws.0.path().join("target/xtask-red").exists());
    assert_eq!(fs::read_to_string(pid_file).unwrap(), pid);
}

const LEAVES_A_TEMP_FILE: &str = "#[test]\nfn leaves_a_file_and_fails() {\n    \
    std::fs::write(std::path::PathBuf::from(std::env::var_os(\"TMPDIR\").unwrap()).join(\"left-by-a-test\"), \"x\").unwrap();\n    \
    panic!(\"as a red test does\");\n}\n";

#[test]
fn red_leaves_nothing_of_its_tests_in_the_temp_directory() {
    let ws = Workspace::pair(1);
    ws.write(
        "crates/c/src/main.rs",
        &format!("{NO_TESTS}\n{LEAVES_A_TEMP_FILE}"),
    );
    ws.commit("red: leaves a file");
    let temp = tempfile::Builder::new()
        .prefix("xtask-pair-temp-")
        .tempdir()
        .unwrap();
    let out = ws
        .xtask(&["red", "HEAD~1..HEAD"])
        .env("TMPDIR", temp.path())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let left: Vec<_> = fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(left.is_empty(), "left in the temp directory: {left:?}");
}

#[test]
fn a_red_run_that_ends_leaves_no_checkout_and_the_next_step_keeps_its_evidence() {
    let ws = Workspace::pair(1);
    ws.write("crates/c/src/main.rs", &expects("the_value_is_two", 2));
    ws.commit("red: the value is two");
    let sha = ws.git(&["rev-parse", "--short", "HEAD"]);
    let out = ws.run_xtask(&["red", "HEAD~1..HEAD"]);
    assert!(out.status.success(), "{}", text(&out));
    ws.assert_no_leftover();
    ws.write("crates/a/src/lib.rs", &value_is(2));
    let out = ws.run_xtask(&["test"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(lines_on_the_checkout(&out).is_empty(), "{}", text(&out));
    let kept =
        ws.0.path()
            .join("target/xtask-red-evidence")
            .join(sha.trim())
            .join("output.txt");
    assert!(kept.exists(), "{}", kept.display());
}

// Only the tests of what the commit changed are run
// (red-runs-the-commits-own-tests).

/// The test programs of `alpha` and `beta` in [`Workspace::marked`], by
/// the mark each leaves when it runs.
const ALPHA_UNIT_AND_DOC: [&str; 3] = ["alpha_lib_unit", "alpha_bin_unit", "alpha_doc"];
const ALPHA_ALL: [&str; 8] = [
    "alpha_lib_unit",
    "alpha_bin_unit",
    "alpha_doc",
    "alpha_first",
    "alpha_second",
    "alpha_dir_root",
    "alpha_dir_part",
    "alpha_renamed",
];
const EVERY_MARK: [&str; 13] = [
    "alpha_lib_unit",
    "alpha_bin_unit",
    "alpha_doc",
    "alpha_first",
    "alpha_second",
    "alpha_dir_root",
    "alpha_dir_part",
    "alpha_renamed",
    "alpha_new",
    "beta_lib_unit",
    "beta_doc",
    "beta_first",
    "beta_second",
];

impl Workspace {
    /// Two packages whose every test leaves a mark in `ran/` when it
    /// runs, and then fails, so that what a red check ran can be read.
    ///
    /// `alpha` has a library with a doc test, a binary, and the
    /// integration tests `first_target` (with a module in the directory
    /// of its name), `second_target`, `dir_target` (`main.rs` and a
    /// module) and `renamed_target` (declared in the manifest). `beta`
    /// has a library and integration tests with two of the same names.
    fn marked() -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-red-marked-")
            .tempdir()
            .unwrap();
        let ws = Workspace(tmp);
        ws.git(&["init", "-q"]);
        let manifest = |name: &str| {
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
        };
        ws.write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/alpha\", \"crates/beta\"]\nresolver = \"3\"\n",
        );
        ws.write(".gitignore", "target\nbuild\nran\n");

        ws.write(
            "crates/alpha/Cargo.toml",
            &format!(
                "{}\n[[test]]\nname = \"renamed_target\"\npath = \"tests/odd_file.rs\"\n",
                manifest("alpha")
            ),
        );
        ws.library("alpha", false);
        ws.write(
            "crates/alpha/src/bin/tool.rs",
            &format!("fn main() {{}}\n\n{}", ws.test("alpha_bin_unit", false)),
        );
        ws.write("crates/alpha/src/notes.md", "notes\n");
        ws.first_target(false);
        ws.write("crates/alpha/tests/first_target/helper.rs", "// helper\n");
        ws.write(
            "crates/alpha/tests/second_target.rs",
            &ws.test("alpha_second", false),
        );
        ws.write(
            "crates/alpha/tests/dir_target/main.rs",
            &format!("mod part;\n\n{}", ws.test("alpha_dir_root", false)),
        );
        ws.write(
            "crates/alpha/tests/dir_target/part.rs",
            &ws.test("alpha_dir_part", false),
        );
        ws.write(
            "crates/alpha/tests/odd_file.rs",
            &ws.test("alpha_renamed", false),
        );
        ws.write("crates/alpha/tests/common/mod.rs", "// shared\n");
        ws.write("crates/alpha/tests/data/input.txt", "input\n");
        ws.write("crates/alpha/tests/data/page.md", "# input\n");
        ws.write("crates/alpha/snapshots/screen.snap", "screen\n");
        ws.write("crates/alpha/README.md", "# alpha\n");
        ws.write("crates/alpha/docs/guide.md", "# guide\n");
        ws.write("crates/alpha/proptest-regressions/lib.txt", "cc 1\n");

        ws.write("crates/beta/Cargo.toml", &manifest("beta"));
        ws.library("beta", false);
        ws.write(
            "crates/beta/tests/first_target.rs",
            &ws.test("beta_first", false),
        );
        ws.write(
            "crates/beta/tests/second_target.rs",
            &ws.test("beta_second", false),
        );
        ws.commit("base");
        ws
    }

    /// The statements that leave the mark `name`.
    fn mark(&self, name: &str) -> String {
        let ran = self.0.path().join("ran");
        format!(
            "std::fs::create_dir_all(r\"{0}\").unwrap();\nstd::fs::write(r\"{0}/{name}\", \"\").unwrap();\n",
            ran.display()
        )
    }

    /// The source of a test that leaves the mark `name`, then passes or
    /// fails.
    fn test(&self, name: &str, passes: bool) -> String {
        format!(
            "#[test]\nfn {name}_marks() {{\n{}assert!({passes});\n}}\n",
            self.mark(name)
        )
    }

    /// The library of `package`: a doc test and a unit test.
    fn library(&self, package: &str, passes: bool) {
        let doc: String = format!(
            "{}assert!({passes});\n",
            self.mark(&format!("{package}_doc"))
        )
        .lines()
        .map(|line| format!("/// {line}\n"))
        .collect();
        self.write(
            &format!("crates/{package}/src/lib.rs"),
            &format!(
                "/// ```\n{doc}/// ```\npub fn one() -> u32 {{\n    1\n}}\n\n{}",
                self.test(&format!("{package}_lib_unit"), passes)
            ),
        );
    }

    fn first_target(&self, passes: bool) {
        self.write(
            "crates/alpha/tests/first_target.rs",
            &format!(
                "#[path = \"first_target/helper.rs\"]\nmod helper;\n\n{}",
                self.test("alpha_first", passes)
            ),
        );
    }

    /// Changes each of `files` by a line that is a comment where the
    /// file has any.
    fn change(&self, files: &[&str]) {
        for file in files {
            let path = self.0.path().join(file);
            let mut text = fs::read_to_string(&path).unwrap();
            text.push_str(if file.ends_with(".rs") {
                "// changed\n"
            } else {
                "# changed\n"
            });
            fs::write(path, text).unwrap();
        }
    }

    /// Commits a change of `files` as a red commit, checks it, and
    /// returns what `red` said and the marks its tests left.
    fn check_change(&self, files: &[&str]) -> (Output, Vec<String>) {
        self.change(files);
        self.commit(&format!("red: changes {}", files.join(" ")));
        self.check_last()
    }

    fn check_last(&self) -> (Output, Vec<String>) {
        let ran = self.0.path().join("ran");
        let _ = fs::remove_dir_all(&ran);
        let out = self.red("HEAD~1..HEAD");
        let mut marks: Vec<String> = fs::read_dir(&ran)
            .map(|dir| {
                dir.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        marks.sort();
        (out, marks)
    }

    /// The commit that changes `files` is red, the tests run are those
    /// of `expected`, and the failing tests named are those.
    fn assert_runs(&self, files: &[&str], expected: &[&str]) {
        let checked = self.check_change(files);
        assert_ran(&format!("{files:?}"), checked, expected);
    }

    /// Writes the new files `added`, changes `changed`, and checks the
    /// red commit of both as [`Workspace::assert_runs`] does.
    fn assert_runs_adding(&self, added: &[&str], changed: &[&str], expected: &[&str]) {
        for file in added {
            assert!(!self.0.path().join(file).exists(), "{file} is there");
            self.write(file, "// added\n");
        }
        self.change(changed);
        self.commit(&format!(
            "red: adds {} and changes {}",
            added.join(" "),
            changed.join(" ")
        ));
        let what = format!("added {added:?}, changed {changed:?}");
        assert_ran(&what, self.check_last(), expected);
    }
}

/// The check of `what` found it red, the tests run are those of
/// `expected`, and the failing tests named are those.
fn assert_ran(what: &str, (out, marks): (Output, Vec<String>), expected: &[&str]) {
    let report = text(&out);
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(marks, expected, "run for {what}\n{report}");
    assert!(out.status.success(), "{what}\n{report}");
    for mark in EVERY_MARK.iter().filter(|m| !m.ends_with("_doc")) {
        assert_eq!(
            report.contains(&format!("{mark}_marks")),
            expected.contains(mark),
            "{mark} for {what}\n{report}"
        );
    }
}

#[test]
fn a_changed_integration_test_runs_that_test_program_only() {
    let ws = Workspace::marked();
    ws.assert_runs(&["crates/alpha/tests/first_target.rs"], &["alpha_first"]);
}

#[test]
fn a_file_in_the_directory_of_a_tests_name_runs_that_test() {
    let ws = Workspace::marked();
    let dir = ["alpha_dir_root", "alpha_dir_part"];
    ws.assert_runs(&["crates/alpha/tests/dir_target/main.rs"], &dir);
    ws.assert_runs(&["crates/alpha/tests/dir_target/part.rs"], &dir);
    ws.assert_runs(
        &["crates/alpha/tests/first_target/helper.rs"],
        &["alpha_first"],
    );
}

#[test]
fn the_targets_of_the_manifest_say_which_test_a_file_is_the_root_of() {
    let ws = Workspace::marked();
    ws.assert_runs(&["crates/alpha/tests/odd_file.rs"], &["alpha_renamed"]);
}

/// What `red` said of a commit it refused because its own tests pass.
fn assert_refused_as_passing(out: &Output, named: &[&str], not_named: &[&str]) {
    let report = text(out);
    assert!(!out.status.success(), "{report}");
    assert!(report.contains("not a red step"), "{report}");
    let why = report.split_once("FAILED: ").unwrap().1;
    for name in named {
        assert!(why.contains(name), "{name} is not named\n{report}");
    }
    for name in not_named {
        assert!(!report.contains(name), "{name} is named\n{report}");
    }
}

#[test]
fn a_commit_whose_own_integration_test_passes_is_refused_though_another_fails() {
    let ws = Workspace::marked();
    ws.first_target(true);
    ws.commit("core: the first target passes");
    let (out, marks) = ws.check_change(&["crates/alpha/tests/first_target.rs"]);
    assert_eq!(marks, ["alpha_first"], "{}", text(&out));
    assert_refused_as_passing(
        &out,
        &["first_target"],
        &[
            "second_target",
            "dir_target",
            "renamed_target",
            "alpha_second",
        ],
    );
}

#[test]
fn a_commit_whose_own_unit_and_doc_tests_pass_is_refused_and_they_are_named() {
    let ws = Workspace::marked();
    ws.library("alpha", true);
    ws.write(
        "crates/alpha/src/bin/tool.rs",
        &format!("fn main() {{}}\n\n{}", ws.test("alpha_bin_unit", true)),
    );
    ws.commit("core: the unit and doc tests pass");
    let (out, marks) = ws.check_change(&["crates/alpha/src/lib.rs"]);
    assert_eq!(
        marks,
        ["alpha_bin_unit", "alpha_doc", "alpha_lib_unit"],
        "{}",
        text(&out)
    );
    assert_refused_as_passing(
        &out,
        &["(lib)", "tool (bin)", "doc tests"],
        &[
            "first_target",
            "second_target",
            "dir_target",
            "renamed_target",
        ],
    );
}

#[test]
fn a_file_under_src_runs_the_unit_and_doc_tests_of_its_package() {
    let ws = Workspace::marked();
    for file in ["src/lib.rs", "src/bin/tool.rs", "src/notes.md"] {
        ws.assert_runs(&[&format!("crates/alpha/{file}")], &ALPHA_UNIT_AND_DOC);
    }
}

#[test]
fn src_and_an_integration_test_run_both() {
    let ws = Workspace::marked();
    let mut expected = ALPHA_UNIT_AND_DOC.to_vec();
    expected.push("alpha_first");
    ws.assert_runs(
        &[
            "crates/alpha/src/lib.rs",
            "crates/alpha/tests/first_target.rs",
        ],
        &expected,
    );
}

#[test]
fn any_other_file_of_a_package_runs_all_its_tests() {
    let ws = Workspace::marked();
    for file in [
        "tests/common/mod.rs",
        "tests/data/input.txt",
        "tests/data/page.md",
        "snapshots/screen.snap",
        "Cargo.toml",
    ] {
        ws.assert_runs(&[&format!("crates/alpha/{file}")], &ALPHA_ALL);
    }
    // A test file that is gone is no target any more.
    fs::remove_file(ws.0.path().join("crates/alpha/tests/second_target.rs")).unwrap();
    ws.commit("red: the second target is gone");
    let (out, marks) = ws.check_last();
    let mut left: Vec<_> = ALPHA_ALL
        .into_iter()
        .filter(|m| *m != "alpha_second")
        .collect();
    left.sort();
    assert_eq!(marks, left, "{}", text(&out));
}

#[test]
fn regression_files_and_markdown_outside_src_and_tests_choose_nothing() {
    let ws = Workspace::marked();
    for file in ["proptest-regressions/lib.txt", "README.md", "docs/guide.md"] {
        let (out, marks) = ws.check_change(&[&format!("crates/alpha/{file}")]);
        let report = text(&out);
        assert!(marks.is_empty(), "{file} ran {marks:?}\n{report}");
        assert!(!out.status.success(), "{file}\n{report}");
        assert!(report.contains("not a red step"), "{file}\n{report}");
    }
    // Beside a file that chooses, they add nothing.
    ws.assert_runs(
        &[
            "crates/alpha/proptest-regressions/lib.txt",
            "crates/alpha/README.md",
            "crates/alpha/tests/first_target.rs",
        ],
        &["alpha_first"],
    );
}

#[test]
fn a_commit_in_two_packages_runs_what_each_package_chooses() {
    let ws = Workspace::marked();
    ws.assert_runs(
        &[
            "crates/alpha/tests/first_target.rs",
            "crates/beta/tests/second_target.rs",
        ],
        &["alpha_first", "beta_second"],
    );
    let mut expected = ALPHA_UNIT_AND_DOC.to_vec();
    expected.push("beta_first");
    ws.assert_runs(
        &[
            "crates/alpha/src/lib.rs",
            "crates/beta/tests/first_target.rs",
        ],
        &expected,
    );
    let mut expected = ALPHA_ALL.to_vec();
    expected.extend(["beta_lib_unit", "beta_doc"]);
    ws.assert_runs(
        &["crates/alpha/Cargo.toml", "crates/beta/src/lib.rs"],
        &expected,
    );
}

#[test]
fn a_commit_that_breaks_a_test_it_would_not_run_does_not_compile() {
    let ws = Workspace::marked();
    ws.write("crates/alpha/tests/second_target.rs", "fn broken( {\n");
    let (out, marks) = ws.check_change(&["crates/alpha/tests/first_target.rs"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("does not compile"), "{}", text(&out));
    assert!(marks.is_empty(), "{marks:?}");
}

/// Signals are Unix.
#[cfg(unix)]
mod a_program_that_dies {
    use super::*;

    /// Adds the integration test `name` and commits it as a red step.
    fn commit_program(repo: &Repo, name: &str, source: &str) {
        fs::create_dir_all(repo.0.path().join("tests")).unwrap();
        fs::write(repo.0.path().join(format!("tests/{name}.rs")), source).unwrap();
        repo.commit(&format!("red: {name}"), BASE);
    }

    /// Aborts, a second after the tests beside it have been printed.
    const ABORTS: &str = "#[test]\nfn calls_abort() {\n    \
        std::thread::sleep(std::time::Duration::from_secs(1));\n    std::process::abort();\n}\n";
    const FAILS_FIRST: &str = "#[test]\nfn fails_first() {\n    assert_eq!(1 + 1, 3);\n}\n";

    /// The one line of `output` that says `program` ended as `how`.
    fn line_saying<'a>(output: &'a str, program: &str, how: &str) -> &'a str {
        output
            .lines()
            .find(|line| line.contains(program) && line.contains(how))
            .unwrap_or_else(|| panic!("no line says that {program} ended with {how}:\n{output}"))
    }

    #[test]
    fn a_program_that_dies_is_no_proof_of_red_and_the_refusal_says_how_it_died() {
        let repo = Repo::new();
        commit_program(&repo, "dies_alone", ABORTS);
        let out = repo.red(&["HEAD~1..HEAD"]);
        let report = text(&out);
        assert!(!out.status.success(), "{report}");
        assert!(report.contains("0 of 1 red commits are red"), "{report}");
        let line = line_saying(&report, "dies_alone", "signal 6 (SIGABRT)");
        assert!(line.contains("calls_abort"), "{line}");
    }

    #[test]
    fn a_program_that_exits_in_the_middle_with_status_zero_is_said_not_to_have_passed() {
        let repo = Repo::new();
        commit_program(
            &repo,
            "leaves_early",
            "#[test]\nfn leaves_with_zero() {\n    std::process::exit(0);\n}\n",
        );
        let out = repo.red(&["HEAD~1..HEAD"]);
        let report = text(&out);
        assert!(!out.status.success(), "{report}");
        assert!(!report.contains("what was run passes"), "{report}");
        let line = line_saying(&report, "leaves_early", "exit status 0");
        assert!(line.contains("leaves_with_zero"), "{line}");
    }

    #[test]
    fn a_test_that_failed_by_name_before_the_program_died_makes_the_commit_red() {
        let repo = Repo::new();
        commit_program(&repo, "fails_then_dies", &format!("{FAILS_FIRST}{ABORTS}"));
        let out = repo.red(&["HEAD~1..HEAD"]);
        let report = text(&out);
        assert!(out.status.success(), "{report}");
        let line = line_saying(&report, "fails_then_dies", "signal 6 (SIGABRT)");
        assert!(line.contains("calls_abort"), "{line}");
        assert!(!line.contains("fails_first"), "{line}");
    }

    #[test]
    fn a_program_that_dies_beside_one_with_a_failing_test_is_said() {
        let repo = Repo::new();
        fs::create_dir_all(repo.0.path().join("tests")).unwrap();
        fs::write(repo.0.path().join("tests/by_name.rs"), FAILS_FIRST).unwrap();
        commit_program(&repo, "dies_beside", ABORTS);
        let out = repo.red(&["HEAD~1..HEAD"]);
        let report = text(&out);
        assert!(out.status.success(), "{report}");
        assert!(report.contains("\n    fails_first\n"), "{report}");
        let line = line_saying(&report, "dies_beside", "signal 6 (SIGABRT)");
        assert!(line.contains("calls_abort"), "{line}");
    }
}

// A file that the commit adds can be used only by what the commit adds
// or changes, which chooses for itself (red-and-a-new-helper-file).

#[test]
fn what_a_commit_adds_under_tests_beside_a_test_runs_that_test_only() {
    let ws = Workspace::marked();
    // A new test that brings its helper.
    ws.write(
        "crates/alpha/tests/new_target.rs",
        &format!("mod new_common;\n\n{}", ws.test("alpha_new", false)),
    );
    ws.assert_runs_adding(
        &["crates/alpha/tests/new_common/mod.rs"],
        &[],
        &["alpha_new"],
    );
    // A change to an existing test that brings a helper, a fixture, a
    // snapshot.
    for added in [
        "crates/alpha/tests/more_common/mod.rs",
        "crates/alpha/tests/data/new.txt",
        "crates/alpha/tests/snapshots/new.snap",
    ] {
        ws.assert_runs_adding(
            &[added],
            &["crates/alpha/tests/first_target.rs"],
            &["alpha_first"],
        );
    }
}

#[test]
fn a_helper_added_beside_a_file_under_src_runs_the_unit_and_doc_tests() {
    let ws = Workspace::marked();
    ws.assert_runs_adding(
        &["crates/alpha/tests/new_common/mod.rs"],
        &["crates/alpha/src/lib.rs"],
        &ALPHA_UNIT_AND_DOC,
    );
}

#[test]
fn an_added_helper_is_judged_within_its_package() {
    let ws = Workspace::marked();
    ws.write("crates/beta/tests/common/mod.rs", "// shared\n");
    ws.commit("core: beta has a helper");
    // alpha adds a helper and changes a test; beta changes its helper.
    let mut expected = vec!["alpha_first"];
    expected.extend(["beta_lib_unit", "beta_doc", "beta_first", "beta_second"]);
    ws.assert_runs_adding(
        &["crates/alpha/tests/new_common/mod.rs"],
        &[
            "crates/alpha/tests/first_target.rs",
            "crates/beta/tests/common/mod.rs",
        ],
        &expected,
    );
    // A test of beta is no user of a helper that alpha adds.
    let mut expected = ALPHA_ALL.to_vec();
    expected.push("beta_first");
    ws.assert_runs_adding(
        &["crates/alpha/tests/more_common/mod.rs"],
        &["crates/beta/tests/first_target.rs"],
        &expected,
    );
}

#[test]
fn what_is_added_with_no_test_to_use_it_runs_all_tests_of_the_package() {
    let ws = Workspace::marked();
    ws.assert_runs_adding(&["crates/alpha/tests/new_common/mod.rs"], &[], &ALPHA_ALL);
    ws.assert_runs_adding(
        &[
            "crates/alpha/tests/more_common/mod.rs",
            "crates/alpha/tests/data/new.txt",
            "crates/alpha/tests/snapshots/new.snap",
        ],
        &[],
        &ALPHA_ALL,
    );
    // A file that chooses nothing is no user of it either.
    ws.assert_runs_adding(
        &["crates/alpha/tests/third_common/mod.rs"],
        &["crates/alpha/README.md"],
        &ALPHA_ALL,
    );
}

#[test]
fn a_helper_that_is_changed_moved_or_deleted_runs_all_tests_beside_a_test() {
    let ws = Workspace::marked();
    let test = "crates/alpha/tests/first_target.rs";
    ws.assert_runs(&["crates/alpha/tests/common/mod.rs", test], &ALPHA_ALL);

    // Moved: git has one file that is gone and one that is new.
    let dir = ws.0.path().join("crates/alpha/tests");
    fs::create_dir_all(dir.join("moved_common")).unwrap();
    fs::rename(dir.join("common/mod.rs"), dir.join("moved_common/mod.rs")).unwrap();
    ws.change(&[test]);
    ws.commit("red: the helper moves");
    assert_ran("a moved helper", ws.check_last(), &ALPHA_ALL);

    fs::remove_file(dir.join("moved_common/mod.rs")).unwrap();
    ws.change(&[test]);
    ws.commit("red: the helper is gone");
    assert_ran("a deleted helper", ws.check_last(), &ALPHA_ALL);
}

#[test]
fn a_file_added_in_the_directory_of_a_tests_name_goes_on_running_that_test() {
    let ws = Workspace::marked();
    ws.assert_runs_adding(
        &["crates/alpha/tests/first_target/more.rs"],
        &[],
        &["alpha_first"],
    );
    ws.assert_runs_adding(
        &["crates/alpha/tests/dir_target/more.rs"],
        &["crates/alpha/tests/first_target.rs"],
        &["alpha_first", "alpha_dir_root", "alpha_dir_part"],
    );
}

#[test]
fn a_new_file_that_is_not_under_tests_runs_all_tests_beside_a_test() {
    let ws = Workspace::marked();
    ws.write("crates/alpha/build.rs", "fn main() {}\n");
    ws.change(&["crates/alpha/tests/first_target.rs"]);
    ws.commit("red: a build script and a test");
    assert_ran("a new build script", ws.check_last(), &ALPHA_ALL);
}

// A check builds the test programs it runs, and beside them only what
// one cargo command with their names builds (red-builds-what-it-runs).

/// A package of [`Workspace::of`]: its name, what its manifest says
/// beside that, and its files with their text.
type Member<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

impl Workspace {
    /// The marks of the test programs in the folder a check builds into.
    /// A test program holds the names of its tests, wherever cargo puts
    /// it; what `cargo check` writes and the binaries hold none.
    fn built(&self) -> Vec<&'static str> {
        self.built_in("build")
    }

    fn built_in(&self, folder: &str) -> Vec<&'static str> {
        let mut programs = Vec::new();
        let mut dirs = vec![self.0.path().join(folder)];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(dir).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_none_or(|e| e == "exe") {
                    programs.push(fs::read(path).unwrap());
                }
            }
        }
        let mut marks: Vec<_> = EVERY_MARK
            .into_iter()
            .filter(|mark| {
                let test = format!("{mark}_marks");
                programs
                    .iter()
                    .any(|p| p.windows(test.len()).any(|part| part == test.as_bytes()))
            })
            .collect();
        marks.sort();
        marks
    }

    /// A workspace of `members`.
    fn of(members: &[Member]) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-red-of-")
            .tempdir()
            .unwrap();
        let ws = Workspace(tmp);
        ws.git(&["init", "-q"]);
        let names: Vec<_> = members
            .iter()
            .map(|(name, ..)| format!("\"crates/{name}\""))
            .collect();
        ws.write(
            "Cargo.toml",
            &format!(
                "[workspace]\nmembers = [{}]\nresolver = \"3\"\n",
                names.join(", ")
            ),
        );
        ws.write(".gitignore", "target\nbuild\nran\n");
        for (name, manifest, files) in members {
            ws.write(
                &format!("crates/{name}/Cargo.toml"),
                &format!(
                    "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{manifest}"
                ),
            );
            for (file, text) in *files {
                ws.write(&format!("crates/{name}/{file}"), text);
            }
        }
        ws.commit("base");
        ws
    }

    /// Commits `source` as the file `test` in a red commit, and checks it.
    fn check_test(&self, test: &str, source: &str) -> Output {
        self.write(test, source);
        self.commit(&format!("red: {test}"));
        self.red("HEAD~1..HEAD")
    }
}

fn assert_red(out: &Output, test: &str) {
    let report = text(out);
    assert!(out.status.success(), "{report}");
    assert!(report.contains("ok, failing tests:"), "{report}");
    assert!(report.contains(&format!("    {test}\n")), "{report}");
}

/// The check says that the commit does not compile and shows cargo's
/// line about `target`.
fn assert_does_not_compile(out: &Output, target: &str) {
    let report = text(out);
    assert!(!out.status.success(), "{report}");
    assert!(report.contains("FAILED: does not compile\n"), "{report}");
    let line = format!("could not compile {target}");
    assert!(report.contains(&line), "no `{line}` in\n{report}");
    assert!(!report.contains(": ran "), "{report}");
}

#[test]
fn a_target_that_is_not_chosen_and_does_not_compile_refuses_the_commit() {
    const WRONG: &str = "fn main() {\n    let _: u32 = \"text\";\n}\n";
    let wrong_test = "#[test]\nfn wrong() {\n    let _: u32 = \"text\";\n}\n";
    for (file, source, target) in [
        (
            "crates/beta/tests/second_target.rs",
            wrong_test,
            "`beta` (test \"second_target\")",
        ),
        ("crates/beta/src/lib.rs", wrong_test, "`beta` (lib test)"),
        (
            "crates/beta/src/bin/program.rs",
            WRONG,
            "`beta` (bin \"program\"",
        ),
        (
            "crates/beta/examples/shown.rs",
            WRONG,
            "`beta` (example \"shown\")",
        ),
        (
            "crates/alpha/examples/shown.rs",
            WRONG,
            "`alpha` (example \"shown\")",
        ),
    ] {
        let ws = Workspace::marked();
        ws.write(file, source);
        ws.commit("core: does not compile");
        let (out, marks) = ws.check_change(&["crates/alpha/tests/first_target.rs"]);
        assert_does_not_compile(&out, target);
        assert!(marks.is_empty(), "{file} ran {marks:?}\n{}", text(&out));
    }
}

#[test]
fn a_commit_that_chooses_nothing_is_refused_before_anything_is_built() {
    let ws = Workspace::marked();
    let (out, marks) = ws.check_change(&["crates/alpha/README.md"]);
    let report = text(&out);
    assert!(!out.status.success(), "{report}");
    assert!(
        report.contains("changes no file that chooses a test"),
        "{report}"
    );
    assert!(marks.is_empty(), "{marks:?}");
    assert!(ws.built().is_empty(), "{:?}", ws.built());
}

#[test]
fn allow_none_builds_nothing_and_goes_on_refusing_a_commit_that_is_not_red() {
    let repo = Repo::new();
    repo.commit("core: plain change", PASSING);
    let out = repo.red(&["HEAD~1..HEAD", "--allow-none"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("no red: commit in"), "{}", text(&out));
    assert!(!repo.0.path().join("build").exists());

    repo.commit("red: passes", &format!("{PASSING}// changed\n"));
    let out = repo.red(&["HEAD~1..HEAD", "--allow-none"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("what was run passes"), "{}", text(&out));
}

/// The manifest says which targets cargo tests. Naming one on cargo's
/// command line builds it whatever the manifest says.
#[test]
fn a_target_the_manifest_does_not_test_is_not_run() {
    let ws = Workspace::of(&[(
        "c",
        "[[bin]]\nname = \"c\"\npath = \"src/main.rs\"\ntest = false\n",
        &[("src/main.rs", NO_TESTS)],
    )]);
    let out = ws.check_test("crates/c/src/main.rs", C_MAIN);
    let report = text(&out);
    assert!(!out.status.success(), "{report}");
    assert!(report.contains("no test program is built"), "{report}");
    assert!(!report.contains("c_fails"), "{report}");
}

#[test]
fn an_example_and_a_bench_that_the_manifest_tests_run_with_all_of_their_package() {
    let ws = Workspace::of(&[(
        "a",
        "[[example]]\nname = \"shown\"\ntest = true\n\n[[bench]]\nname = \"timed\"\ntest = true\n",
        &[
            ("src/lib.rs", ADD),
            (
                "examples/shown.rs",
                "fn main() {}\n\n#[test]\nfn example_fails() {\n    assert_eq!(1, 2);\n}\n",
            ),
            (
                "benches/timed.rs",
                "#[test]\nfn bench_fails() {\n    assert_eq!(1, 2);\n}\n",
            ),
        ],
    )]);
    ws.change(&["crates/a/Cargo.toml"]);
    ws.commit("red: the manifest");
    let out = ws.red("HEAD~1..HEAD");
    assert_red(&out, "example_fails");
    assert_red(&out, "bench_fails");
}

/// `a` has a feature that only the tests of `b` ask for, so it is on
/// where cargo builds both together. `d` uses `a` and says nothing of it.
fn with_a_feature_from_beside() -> Workspace {
    Workspace::of(&[
        (
            "a",
            "[features]\nextra = []\n",
            &[(
                "src/lib.rs",
                "pub fn has_extra() -> bool {\n    cfg!(feature = \"extra\")\n}\n",
            )],
        ),
        (
            "b",
            "[dev-dependencies]\na = { path = \"../a\", features = [\"extra\"] }\n",
            &[("src/lib.rs", ADD)],
        ),
        (
            "d",
            "[dependencies]\na = { path = \"../a\" }\n",
            &[(
                "src/lib.rs",
                "pub fn has_extra() -> bool {\n    a::has_extra()\n}\n",
            )],
        ),
    ])
}

#[test]
fn the_tests_of_a_package_have_the_features_that_another_package_asks_for() {
    let ws = with_a_feature_from_beside();
    let out = ws.check_test(
        "crates/a/tests/own.rs",
        "#![cfg(feature = \"extra\")]\n\n#[test]\nfn own_fails() {\n    assert!(!a::has_extra());\n}\n",
    );
    assert_red(&out, "own_fails");
    let out = ws.check_test(
        "crates/a/src/lib.rs",
        "pub fn has_extra() -> bool {\n    cfg!(feature = \"extra\")\n}\n\n\
         #[cfg(feature = \"extra\")]\n#[test]\nfn unit_fails() {\n    assert!(!has_extra());\n}\n",
    );
    assert_red(&out, "unit_fails");
}

#[test]
fn a_dependency_of_the_tests_has_the_features_that_another_package_asks_for() {
    let ws = with_a_feature_from_beside();
    let source = |expected: &str| {
        format!("#[test]\nfn uses_it() {{\n    assert!({expected}d::has_extra());\n}}\n")
    };
    let out = ws.check_test("crates/d/tests/uses.rs", &source("!"));
    assert_red(&out, "uses_it");
    // Without the feature this one would fail and be taken for red.
    let out = ws.check_test("crates/d/tests/uses.rs", &source(""));
    assert_refused_as_passing(&out, &["d uses (test)"], &[]);
}

/// The test of `a` that starts the program of `c`, of which cargo knows
/// nothing, and expects it to print `two`. `build` comes before.
fn starts_the_program(build: &str) -> String {
    format!(
        "use std::process::Command;\n\n#[test]\nfn the_program_says_two() {{\n    \
         let target = std::path::Path::new(env!(\"CARGO_TARGET_TMPDIR\")).parent().unwrap();\n    \
         {build}let name = format!(\"c{{}}\", std::env::consts::EXE_SUFFIX);\n    \
         let out = Command::new(target.join(\"debug\").join(name)).output().unwrap();\n    \
         assert_eq!(String::from_utf8_lossy(&out.stdout), \"two\");\n}}\n"
    )
}

const BUILDS_IT: &str = "let built = Command::new(env!(\"CARGO\"))\
    .args([\"build\", \"--offline\", \"-p\", \"c\", \"--target-dir\"]).arg(target).status();\n    \
    assert!(built.unwrap().success());\n    ";

/// `c` has an integration test, for which cargo builds its program too.
#[test]
fn a_test_that_starts_a_program_of_another_package_starts_that_of_its_own_commit() {
    for build in ["", BUILDS_IT] {
        let ws = Workspace::of(&[
            ("a", "", &[("src/lib.rs", ADD)]),
            (
                "c",
                "",
                &[
                    ("src/main.rs", "fn main() {\n    print!(\"one\");\n}\n"),
                    ("tests/t.rs", A_PASSES),
                ],
            ),
        ]);
        let source = starts_the_program(build);
        let out = ws.check_test("crates/a/tests/starts.rs", &source);
        assert_red(&out, "the_program_says_two");
        let output = fs::read_to_string(
            ws.0.path()
                .join("target/xtask-red-evidence")
                .join(ws.git(&["rev-parse", "--short", "HEAD"]).trim())
                .join("output.txt"),
        )
        .unwrap();
        assert!(output.contains("left: \"one\""), "{output}");

        // The program of the commit before still lies in the folder.
        ws.write(
            "crates/c/src/main.rs",
            "fn main() {\n    print!(\"two\");\n}\n",
        );
        ws.commit("core: two");
        let out = ws.check_test("crates/a/tests/starts.rs", &format!("{source}// changed\n"));
        assert_refused_as_passing(&out, &["a starts (test)"], &[]);
    }
}

#[test]
fn a_test_program_of_an_earlier_commit_is_not_run() {
    let ws = Workspace::marked();
    ws.write(
        "crates/alpha/tests/new_target.rs",
        &ws.test("alpha_new", false),
    );
    ws.commit("red: a new target");
    assert_ran("a new target", ws.check_last(), &["alpha_new"]);

    // The same test passes now, and its failing program lies there.
    ws.write(
        "crates/alpha/tests/new_target.rs",
        &ws.test("alpha_new", true),
    );
    ws.commit("red: the new target passes");
    let (out, marks) = ws.check_last();
    assert_eq!(marks, ["alpha_new"], "{}", text(&out));
    assert_refused_as_passing(&out, &["alpha new_target (test)"], &[]);

    // The test is gone, its programs are not.
    assert!(ws.built().contains(&"alpha_new"));
    fs::remove_file(ws.0.path().join("crates/alpha/tests/new_target.rs")).unwrap();
    ws.commit("red: the new target is gone");
    assert_ran("a target that is gone", ws.check_last(), &ALPHA_ALL);
}

#[test]
fn the_test_step_goes_on_building_and_running_every_test_program() {
    let ws = Workspace::marked();
    // The step stops at the first package whose doc tests fail.
    ws.library("alpha", true);
    ws.library("beta", true);
    let locked = Command::new(env!("CARGO"))
        .args(["generate-lockfile", "--offline"])
        .current_dir(ws.0.path())
        .output()
        .unwrap();
    assert!(locked.status.success(), "{}", text(&locked));
    let out = ws.run_xtask(&["test"]);
    let mut all: Vec<_> = EVERY_MARK
        .into_iter()
        .filter(|m| *m != "alpha_new")
        .collect();
    all.sort();
    let ran = |mark: &&str| ws.0.path().join("ran").join(mark).exists();
    let marks: Vec<_> = EVERY_MARK.into_iter().filter(ran).collect();
    assert_eq!(marks.len(), all.len(), "{marks:?}\n{}", text(&out));
    all.retain(|mark| !mark.ends_with("_doc"));
    assert_eq!(ws.built_in("target"), all);
}

/// [`Workspace::marked`], where the second test of `beta` has a name of
/// its own, `of_beta`.
fn with_a_name_of_its_own() -> Workspace {
    let ws = Workspace::marked();
    fs::remove_file(ws.0.path().join("crates/beta/tests/second_target.rs")).unwrap();
    ws.write(
        "crates/beta/tests/of_beta.rs",
        &ws.test("beta_second", false),
    );
    ws.commit("core: beta has a test of a name of its own");
    ws
}

/// All test programs of `chosen` are built, and beside them at most
/// those of `beside`: cargo is given the names of targets and not of
/// packages, so that it unites the features of the whole workspace.
fn assert_built(ws: &Workspace, chosen: &[&str], beside: &[&str]) {
    let built = ws.built();
    for mark in chosen.iter().filter(|m| !m.ends_with("_doc")) {
        assert!(built.contains(mark), "{mark} is not built: {built:?}");
    }
    for mark in &built {
        assert!(
            chosen.contains(mark) || beside.contains(mark),
            "{mark} is built for {chosen:?}: {built:?}"
        );
    }
}

#[test]
fn a_changed_integration_test_builds_the_tests_of_its_name_only() {
    let ws = with_a_name_of_its_own();
    ws.assert_runs(&["crates/alpha/tests/first_target.rs"], &["alpha_first"]);
    assert_built(&ws, &["alpha_first"], &["beta_first"]);
}

#[test]
fn a_changed_integration_test_of_a_name_of_its_own_is_the_one_program_built() {
    let ws = with_a_name_of_its_own();
    ws.assert_runs(&["crates/beta/tests/of_beta.rs"], &["beta_second"]);
    assert_built(&ws, &["beta_second"], &[]);
}

#[test]
fn a_file_under_src_builds_unit_test_programs_only() {
    let ws = with_a_name_of_its_own();
    ws.assert_runs(&["crates/alpha/src/lib.rs"], &ALPHA_UNIT_AND_DOC);
    assert_built(&ws, &ALPHA_UNIT_AND_DOC, &["beta_lib_unit"]);
}

#[test]
fn any_other_file_builds_no_test_of_another_name_than_those_of_its_package() {
    let ws = with_a_name_of_its_own();
    ws.assert_runs(&["crates/alpha/tests/common/mod.rs"], &ALPHA_ALL);
    assert_built(&ws, &ALPHA_ALL, &["beta_lib_unit", "beta_first"]);
}

#[test]
fn a_commit_in_two_packages_builds_what_each_package_chooses() {
    let ws = with_a_name_of_its_own();
    let chosen = ["alpha_renamed", "beta_second"];
    ws.assert_runs(
        &[
            "crates/alpha/tests/odd_file.rs",
            "crates/beta/tests/of_beta.rs",
        ],
        &chosen,
    );
    assert_built(&ws, &chosen, &[]);
}

#[test]
fn a_commit_that_does_not_compile_is_refused_before_a_test_program_is_built() {
    let ws = Workspace::marked();
    // It is compiled after `beta`, and so after most test programs
    // where they are built in the same step.
    ws.write(
        "crates/beta/examples/shown.rs",
        "fn main() {\n    let _: String = beta::one();\n}\n",
    );
    ws.commit("core: does not compile");
    let (out, marks) = ws.check_change(&["crates/alpha/tests/first_target.rs"]);
    assert_does_not_compile(&out, "`beta` (example \"shown\")");
    assert!(marks.is_empty(), "{marks:?}");
    assert!(ws.built().is_empty(), "{:?}", ws.built());
}

#[test]
fn a_doc_test_of_the_choice_that_does_not_compile_refuses_the_commit() {
    let ws = Workspace::new();
    let doc = |code: &str| format!("/// ```\n/// {code}\n/// ```\n{ADD}");
    // Also beside a unit test that fails.
    for beside in ["", A_FAILS] {
        let out = ws.check_test(
            "crates/a/src/lib.rs",
            &format!("{}\n{beside}", doc("a::is_not_there();")),
        );
        let report = text(&out);
        assert!(!out.status.success(), "{report}");
        assert!(report.contains("FAILED: does not compile\n"), "{report}");
        assert!(report.contains("is_not_there"), "{report}");
    }
    // One that compiles and fails is red.
    let out = ws.check_test("crates/a/src/lib.rs", &doc("assert_eq!(a::add(1, 1), 3);"));
    assert!(out.status.success(), "{}", text(&out));
}
