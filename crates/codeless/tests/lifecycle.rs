//! Entering and leaving the terminal, on the real binary in a PTY: the
//! terminal is given back in the modes a shell needs however codeless
//! ends. Uses the debug-only `--debug-hold` and `--debug-panic` hooks.
#![cfg(debug_assertions)]

use std::path::Path;
use std::time::Duration;

use codeless_ptytest::{Harness, Modes, Options, Signal, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

const HOLDING: &str = "codeless: holding, q to quit";

/// The modes a shell expects to find after codeless has exited.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// codeless in `--debug-hold`, once it has entered the terminal.
fn holding() -> Harness {
    let harness = Harness::spawn(codeless(), &["--debug-hold"], SIZE, Options::default()).unwrap();
    harness.wait_for(|s| s.contains(HOLDING), TIMEOUT).unwrap();
    harness
}

#[test]
fn entering_sets_raw_mode_alternate_screen_hidden_cursor_and_bracketed_paste() {
    let harness = holding();
    assert_eq!(
        harness.modes().unwrap(),
        Modes {
            raw: true,
            alternate_screen: true,
            cursor_visible: false,
            bracketed_paste: true,
        }
    );
}

#[test]
fn q_leaves_the_terminal_restored_and_exits_0() {
    let harness = holding();
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{status:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn keys_other_than_q_do_not_quit() {
    let harness = holding();
    harness.send_keys("x").unwrap();
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn sigterm_leaves_the_terminal_restored_and_exits_143() {
    let harness = holding();
    harness.signal(Signal::Term).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 128 + 15, "{status:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn sighup_leaves_the_terminal_restored_and_exits_129() {
    let harness = holding();
    harness.signal(Signal::Hup).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 128 + 1, "{status:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

#[test]
fn a_panic_leaves_the_terminal_restored_and_its_message_reaches_stderr() {
    let harness = Harness::spawn(codeless(), &["--debug-panic"], SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 101, "{status:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED);
    // The PTY merges stderr into the screen; the message is printed
    // after leaving the alternate screen, so it is on the main screen.
    let screen = harness.screen();
    assert!(screen.contains("panicked"), "{screen}");
    assert!(screen.contains("--debug-panic"), "{screen}");
}

#[test]
fn the_debug_hooks_are_not_shown_in_help() {
    let harness = Harness::spawn(codeless(), &["--help"], SIZE, Options::default()).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    assert!(screen.contains("--no-query"), "{screen}");
    assert!(!screen.contains("--debug"), "{screen}");
}
