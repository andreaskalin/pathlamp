//! `codeless --version` and `-V`, as a black box: stdout, exit status and help.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .env_remove("CODELESS")
        .output()
        .unwrap()
}

#[test]
fn long_version_flag_prints_name_and_version() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("codeless {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn short_version_flag_prints_name_and_version() {
    let output = run(&["-V"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("codeless {}\n", env!("CARGO_PKG_VERSION"))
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
