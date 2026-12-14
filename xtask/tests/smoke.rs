//! `xtask smoke` against a fake `pathlamp` (a shell script that answers
//! like the real one, or does not), in a scratch root with a README.md.
//! The real binary is run by the Windows job and by hand.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

/// A scratch root and a fake binary whose script is `body`.
fn smoke(body: &str) -> Output {
    let tmp = tempfile::Builder::new()
        .prefix("xtask-smoke-")
        .tempdir()
        .unwrap();
    fs::write(tmp.path().join("README.md"), "# pathlamp\n").unwrap();
    let bin = tmp.path().join("fake-pathlamp");
    fs::write(&bin, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    run(tmp.path(), &bin)
}

fn run(root: &Path, bin: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["smoke", "--bin"])
        .arg(bin)
        .arg("--root")
        .arg(root)
        .output()
        .unwrap()
}

const WELL_BEHAVED: &str = r#"case "$1" in
  render) echo "pathlamp" ;;
  run) echo '{"headings":[]}' ;;
  caps) echo "color: rgb (env)" ;;
  *) exit 3 ;;
esac"#;

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn a_binary_that_answers_every_step_passes_and_each_step_is_named() {
    let out = smoke(WELL_BEHAVED);
    let text = text(&out);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("xtask: smoke"), "{text}");
    assert!(text.contains("render README.md"), "{text}");
    assert!(text.contains("caps"), "{text}");
}

#[test]
fn a_step_that_exits_non_zero_fails_the_run_and_names_the_step() {
    let out = smoke(r#"[ "$1" = caps ] && exit 2; echo pathlamp color: '{"headings":[]}'"#);
    let text = text(&out);
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("caps"), "{text}");
}

#[test]
fn a_step_whose_output_lacks_its_word_fails_the_run() {
    let out = smoke("echo nothing useful");
    assert!(!out.status.success(), "{}", text(&out));
}

#[test]
fn the_binary_runs_without_a_terminal_on_its_standard_input() {
    let out = smoke(&format!("[ -t 0 ] && exit 9\n{WELL_BEHAVED}"));
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn a_missing_binary_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run(tmp.path(), &tmp.path().join("no-such-pathlamp"));
    assert!(!out.status.success());
}
