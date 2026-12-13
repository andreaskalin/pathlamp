//! `pathlamp --version` and `-V`, as a black box: stdout, exit status and help.

mod common;

use std::process::Output;

fn run(args: &[&str]) -> Output {
    common::pathlamp()
        .args(args)
        .env_remove("PATHLAMP")
        .output()
        .unwrap()
}

#[test]
fn long_version_flag_prints_name_and_version() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("pathlamp {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn short_version_flag_prints_name_and_version() {
    let output = run(&["-V"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("pathlamp {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_lists_the_version_flag() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("-V, --version"),
        "help does not list the version flag:\n{stdout}"
    );
}
