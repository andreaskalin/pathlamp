//! In place, with no alternate screen: `-X`, `CODELESS=-X` and
//! `--set term.alternate_screen=false` leave the last frame on the
//! terminal's main screen when codeless quits, as `less -X` does; the
//! default and a terminal without an alternate screen are checked too.
//! On the real binary in a PTY.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use codeless_ptytest::{Harness, Modes, Options, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The modes a shell expects to find.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// What the shell prints once codeless has exited: it lands where
/// codeless left the cursor.
const MARK: &str = "MARK";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A document of a hundred rows, `row-001` to `row-100`, longer than
/// the screen.
fn document() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("alternate-screen");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rows.txt");
    let text: String = (1..=100).map(|n| format!("row-{n:03}\n")).collect();
    fs::write(&path, text).unwrap();
    path
}

fn options(term: &str) -> Options {
    Options {
        term: term.into(),
        // `--no-query` goes to codeless, not to the shell.
        no_query: false,
        ..Options::default()
    }
}

/// `env codeless --no-query ARGS FILE` under `sh -c`, which prints
/// [`MARK`] after it and exits with codeless's status; once the document
/// is on the screen.
fn viewing(env: &str, args: &str, term: &str) -> Harness {
    let script = format!(
        "{env} '{}' --no-query {args} '{}'; status=$?; printf {MARK}; exit $status",
        codeless().display(),
        document().display()
    );
    let harness = Harness::spawn("/bin/sh", &["-c", &script], SIZE, options(term)).unwrap();
    harness
        .wait_for(|s| s.contains("row-001"), TIMEOUT)
        .unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// `j`, then `q`: the frame after `j` must still be on the main screen
/// after the exit, scrolled up one row by the newline after it, with the
/// cursor at the start of the last row (where the shell's [`MARK`]
/// lands), no `1049` mode written, the modes restored and status 0.
fn assert_in_place(harness: &Harness) {
    harness.send_keys("j").unwrap();
    let last_frame = harness
        .wait_for(|s| s.contains("row-002") && !s.contains("row-001"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{status:?}");
    let bytes = written(harness);
    assert!(!bytes.contains("\x1b[?1049"), "{bytes:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
    let screen = harness.screen();
    let rows = screen.rows();
    let shown = last_frame.rows();
    assert_eq!(rows[..rows.len() - 1], shown[1..], "{screen}");
    assert_eq!(rows[rows.len() - 1], MARK, "{screen}");
}

#[test]
fn dash_x_leaves_the_last_frame_on_the_main_screen() {
    assert_in_place(&viewing("", "-X", "xterm-256color"));
}

#[test]
fn codeless_dash_x_in_the_environment_does_the_same() {
    assert_in_place(&viewing("CODELESS=-X", "", "xterm-256color"));
}

#[test]
fn the_option_set_false_does_the_same() {
    assert_in_place(&viewing(
        "",
        "--set term.alternate_screen=false",
        "xterm-256color",
    ));
}

#[test]
fn a_terminal_without_an_alternate_screen_enters_none_with_the_option_true() {
    let harness = viewing("", "", "vt100");
    assert!(
        !written(&harness).contains("1049"),
        "{:?}",
        written(&harness)
    );
    assert!(!harness.modes().unwrap().alternate_screen);
    assert_in_place(&harness);
}

#[test]
fn by_default_the_alternate_screen_is_entered_and_left() {
    let harness = viewing("", "", "xterm-256color");
    assert!(harness.modes().unwrap().alternate_screen);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    let bytes = written(&harness);
    assert_eq!(bytes.matches("\x1b[?1049h").count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches("\x1b[?1049l").count(), 1, "{bytes:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
    assert!(!harness.screen().contains("row-001"));
}
