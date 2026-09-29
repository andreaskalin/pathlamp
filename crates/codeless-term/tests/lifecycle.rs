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
