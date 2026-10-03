//! Runs the built xtask binary against a throwaway workspace.
//! Never runs `ci` or `test` against the real workspace: that would recurse.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const CLEAN: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
const MISFORMATTED: &str = "pub fn add(a:i32,b:i32)->i32{a+b}\n";
const CLIPPY_WARNING: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    return a + b;\n}\n";

struct Scratch(PathBuf);

impl Scratch {
    fn new(lib_rs: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("xtask-scratch-{}-{n}", std::process::id()));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n",
        )
        .unwrap();
        fs::write(dir.join("src/lib.rs"), lib_rs).unwrap();
        let real_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        fs::copy(real_root.join("deny.toml"), dir.join("deny.toml")).unwrap();
        fs::write(
            dir.join("THIRD-PARTY.md"),
            "# Third-party\n\n| Crate | Version | Licence |\n|---|---|---|\n",
        )
        .unwrap();
        Scratch(dir)
    }

    fn xtask(&self, args: &[&str]) -> Output {
        run_xtask(&self.0, args)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_xtask(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .arg("--root")
        .arg(root)
        // Each scratch workspace builds into its own target, even when the
        // caller shares one: the scratch crates all have the same name.
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn ci_on_clean_workspace_passes_and_names_every_sub_task() {
    let scratch = Scratch::new(CLEAN);
    // Advisories need the RustSec database (network); the licence tests cover the rest.
    let out = scratch.xtask(&["ci", "--deny-checks", "licenses,bans"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    let positions: Vec<_> = ["fmt", "clippy", "test", "deny", "third-party", "scripts"]
        .iter()
        .map(|name| {
            text.find(&format!("xtask: {name}"))
                .unwrap_or_else(|| panic!("{name} not printed in {text}"))
        })
        .collect();
    assert!(positions.is_sorted(), "sub-tasks out of order: {text}");
}

#[test]
fn fmt_alone_fails_on_misformatted_file_without_running_others() {
    let scratch = Scratch::new(MISFORMATTED);
    let out = scratch.xtask(&["fmt"]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: fmt"));
    assert!(!text.contains("xtask: clippy"));
    assert!(!text.contains("xtask: test"));
}

#[test]
fn clippy_alone_fails_on_warning() {
    let scratch = Scratch::new(CLIPPY_WARNING);
    let out = scratch.xtask(&["clippy"]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("xtask: clippy"));
}

#[test]
fn ci_stops_at_broken_fmt_and_names_it() {
    let scratch = Scratch::new(MISFORMATTED);
    let out = scratch.xtask(&["ci"]);
    assert!(!out.status.success());
    let text = stdout(&out);
    assert!(text.contains("xtask: fmt"));
    assert!(!text.contains("xtask: clippy"));
    assert!(!text.contains("xtask: test"));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("fmt failed"), "{err}");
}

#[test]
fn unknown_sub_command_prints_usage_and_fails() {
    let scratch = Scratch::new(CLEAN);
    let out = scratch.xtask(&["frobnicate"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage"));
}

const PASSING_TEST: &str = "#[test]\nfn passes() {\n    assert_eq!(1 + 1, 2);\n}\n";
const FAILING_TEST: &str = "#[test]\nfn fails() {\n    assert_eq!(1 + 1, 3);\n}\n";

#[test]
fn stress_repeats_the_tests_and_passes_when_every_run_passes() {
    let scratch = Scratch::new(&format!("{CLEAN}{PASSING_TEST}"));
    let out = scratch.xtask(&["stress", "--runs", "3", "--packages", "scratch"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("xtask: stress"), "{text}");
    assert!(text.contains("3 of 3 runs passed"), "{text}");
}

#[test]
fn stress_fails_and_counts_the_failed_runs() {
    let scratch = Scratch::new(&format!("{CLEAN}{FAILING_TEST}"));
    let out = scratch.xtask(&["stress", "--runs", "2", "--packages", "scratch"]);
    assert!(!out.status.success());
    assert!(stdout(&out).contains("0 of 2 runs passed"), "{out:?}");
}
