//! `enter` and `leave` in a real pseudo-terminal, through the
//! `codeless-term-fixture` binary.

use std::path::Path;
use std::time::Duration;

use codeless_ptytest::{Harness, Modes, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// Runs the fixture through `steps` to its exit, and returns the
/// terminal it left behind.
fn after(steps: &[&str]) -> (Modes, Screen) {
    let fixture = Path::new(env!("CARGO_BIN_EXE_codeless-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(
        status.success(),
        "{steps:?}: {status:?}\n{}",
        harness.screen()
    );
    (harness.modes().unwrap(), harness.screen())
}

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

#[test]
fn enter_then_leave_restores_every_mode() {
    let (modes, screen) = after(&["enter", "leave"]);
    assert_eq!(modes, RESTORED);
    assert!(screen.contains("done"), "{screen}");
}

#[test]
fn enter_and_leave_twice_leaves_the_same_terminal_as_once() {
    assert_eq!(
        after(&["enter", "leave", "enter", "leave"]),
        after(&["enter", "leave"])
    );
}

#[test]
fn leave_twice_leaves_the_same_terminal_as_once() {
    assert_eq!(
        after(&["enter", "leave", "leave"]),
        after(&["enter", "leave"])
    );
}

#[test]
fn enter_twice_needs_only_one_leave() {
    assert_eq!(
        after(&["enter", "enter", "leave"]),
        after(&["enter", "leave"])
    );
}

#[test]
fn leave_without_enter_changes_nothing() {
    assert_eq!(after(&["leave"]), after(&[]));
}

#[test]
fn a_fixture_that_never_leaves_is_seen_in_raw_mode() {
    // The control: without `leave`, the modes stay set after exit.
    let (modes, _) = after(&["enter"]);
    assert_eq!(
        modes,
        Modes {
            raw: true,
            alternate_screen: true,
            cursor_visible: false,
            bracketed_paste: true,
        }
    );
}

/// Every byte the fixture wrote running `steps` to its exit.
fn written(steps: &[&str]) -> String {
    let fixture = Path::new(env!("CARGO_BIN_EXE_codeless-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(
        status.success(),
        "{steps:?}: {status:?}\n{}",
        harness.screen()
    );
    String::from_utf8_lossy(&harness.output()).into_owned()
}

const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1002l\x1b[?1000l";

#[test]
fn entering_with_the_mouse_allowed_turns_the_three_modes_on_and_leaving_off() {
    let bytes = written(&["mouse", "enter", "leave"]);
    assert_eq!(bytes.matches(MOUSE_ON).count(), 1, "{bytes:?}");
    assert!(!bytes.contains("1003"), "{bytes:?}");
    let on = bytes.find(MOUSE_ON).unwrap();
    let off = bytes.find(MOUSE_OFF).expect("the modes cleared");
    assert!(on < off, "{bytes:?}");
    assert_eq!(bytes.matches(MOUSE_OFF).count(), 1, "{bytes:?}");
}

#[test]
fn entering_without_the_mouse_allowed_writes_no_mouse_mode() {
    let bytes = written(&["enter", "leave"]);
    assert!(!bytes.contains("\x1b[?100"), "{bytes:?}");
}

#[test]
fn turning_the_mouse_off_clears_the_modes_once_and_leaving_writes_nothing_more() {
    let bytes = written(&["mouse", "enter", "mouse-off", "mouse-off", "leave"]);
    assert_eq!(bytes.matches(MOUSE_ON).count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches(MOUSE_OFF).count(), 1, "{bytes:?}");
}

#[test]
fn turning_the_mouse_back_on_writes_the_modes_again() {
    let bytes = written(&["mouse", "enter", "mouse-off", "mouse-on", "leave"]);
    assert_eq!(bytes.matches(MOUSE_ON).count(), 2, "{bytes:?}");
    assert_eq!(bytes.matches(MOUSE_OFF).count(), 2, "{bytes:?}");
    let off = bytes.find(MOUSE_OFF).unwrap();
    let again = bytes.rfind(MOUSE_ON).unwrap();
    assert!(off < again, "{bytes:?}");
}

#[test]
fn entering_again_turns_the_mouse_on_again() {
    let bytes = written(&["mouse", "enter", "leave", "enter", "leave"]);
    assert_eq!(bytes.matches(MOUSE_ON).count(), 2, "{bytes:?}");
    assert_eq!(bytes.matches(MOUSE_OFF).count(), 2, "{bytes:?}");
}

#[test]
fn turning_the_mouse_on_without_allowing_it_is_refused() {
    let fixture = Path::new(env!("CARGO_BIN_EXE_codeless-term-fixture"));
    let harness =
        Harness::spawn(fixture, &["enter", "mouse-on"], SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(!status.success(), "{status:?}");
    let bytes = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(!bytes.contains(MOUSE_ON), "{bytes:?}");
}
