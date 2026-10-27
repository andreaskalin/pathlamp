//! How the binary's exit status follows its output: a reader that closed
//! early (`| head`) is a normal end, any other write error is a failure.

use std::fs::OpenOptions;
use std::path::Path;
use std::process::{Command, Stdio};

fn render() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
    command.arg("render").arg(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/markdown/blocks.md")
            .canonicalize()
            .unwrap(),
    );
    command.stdin(Stdio::null()).stderr(Stdio::null());
    command
}

#[test]
fn a_closed_reader_ends_the_output_with_status_0() {
    let mut child = render().stdout(Stdio::piped()).spawn().unwrap();
    drop(child.stdout.take());
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

#[cfg(target_os = "linux")]
#[test]
fn any_other_write_error_ends_with_status_1() {
    let full = OpenOptions::new().write(true).open("/dev/full").unwrap();
    let status = render().stdout(full).status().unwrap();
    assert_eq!(status.code(), Some(1));
}
