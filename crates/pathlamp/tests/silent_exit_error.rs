//! An error that ends the binary is said: one `pathlamp: <error>` line
//! on standard error and exit status 1, never a silent failure. A closed
//! reader stays silent (status 0), and a mode that prints its own message
//! does not print it twice.

mod common;

use std::path::Path;
use std::process::{Command, Stdio};

fn blocks() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/markdown/blocks.md")
        .canonicalize()
        .unwrap()
}

fn render(file: &Path) -> Command {
    let mut command = common::pathlamp();
    command.arg("render").arg(file).stdin(Stdio::null());
    command
}

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[cfg(target_os = "linux")]
fn render_into_full_disk() -> std::process::Output {
    use std::fs::OpenOptions;

    let full = OpenOptions::new().write(true).open("/dev/full").unwrap();
    render(&blocks())
        .stdout(full)
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn a_write_error_that_ends_the_run_is_said_on_one_line() {
    let output = render_into_full_disk();
    assert_eq!(output.status.code(), Some(1));
    let said = lines(&output.stderr);
    assert_eq!(said.len(), 1, "stderr was {said:?}");
    assert!(said[0].starts_with("pathlamp: "), "stderr was {said:?}");
    assert!(said[0].len() > "pathlamp: ".len(), "no reason in {said:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn the_said_error_holds_no_control_character() {
    let output = render_into_full_disk();
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(!text.is_empty(), "nothing was said");
    assert!(
        text.chars().all(|c| !c.is_control() || c == '\n'),
        "stderr was {text:?}"
    );
}

#[test]
fn a_closed_reader_is_silent_with_status_0() {
    let mut child = render(&blocks())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty(), "stderr was {:?}", output.stderr);
}

#[test]
fn a_mode_that_says_its_own_error_says_it_once() {
    let missing = Path::new("/nonexistent-pathlamp-dir/a\u{1b}b");
    let output = render(missing)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let said = lines(&output.stderr);
    assert_eq!(said.len(), 1, "stderr was {said:?}");
    assert_eq!(said[0].matches("cannot read").count(), 1, "{said:?}");
    assert!(!said[0].contains('\u{1b}'), "raw escape in {said:?}");
    assert!(output.stdout.is_empty());
}
