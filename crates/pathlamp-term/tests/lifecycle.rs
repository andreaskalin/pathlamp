//! `enter` and `leave` in a real pseudo-terminal, through the
//! `pathlamp-term-fixture` binary.

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// Runs the fixture through `steps` to its exit, and returns the
/// terminal it left behind.
fn after(steps: &[&str]) -> (Modes, Screen) {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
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
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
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
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness =
        Harness::spawn(fixture, &["enter", "mouse-on"], SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(!status.success(), "{status:?}");
    let bytes = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(!bytes.contains(MOUSE_ON), "{bytes:?}");
}

// The lifecycle switch: `configure(alternate_screen, bracketed_paste)`
// before `enter` (the fixture's `in-place` and `no-paste`).

const ALTERNATE_ON: &str = "\x1b[?1049h";
const ALTERNATE_OFF: &str = "\x1b[?1049l";

#[test]
fn in_place_entering_and_leaving_write_no_alternate_screen_mode() {
    let bytes = written(&["in-place", "enter", "leave"]);
    assert!(!bytes.contains("1049"), "{bytes:?}");
    assert!(bytes.contains("\x1b[?2004h"), "{bytes:?}");
    assert!(bytes.contains("\x1b[?2004l"), "{bytes:?}");
}

#[test]
fn in_place_entered_is_raw_mode_hidden_cursor_and_bracketed_paste_on_the_main_screen() {
    let (modes, _) = after(&["in-place", "enter"]);
    assert_eq!(
        modes,
        Modes {
            raw: true,
            alternate_screen: false,
            cursor_visible: false,
            bracketed_paste: true,
        }
    );
}

#[test]
fn in_place_leave_restores_every_mode_with_the_cursor_at_the_start_of_the_last_row() {
    let (modes, screen) = after(&["in-place", "enter", "leave"]);
    assert_eq!(modes, RESTORED);
    // `done` is written where leaving left the cursor; its own newline
    // scrolls it up one row.
    let rows = screen.rows();
    assert_eq!(rows[rows.len() - 2], "done", "{screen}");
    assert_eq!(rows[rows.len() - 1], "", "{screen}");
}

#[test]
fn in_place_leave_erases_the_last_row_and_keeps_the_rows_above() {
    let (_, screen) = after(&["in-place", "enter", "frame", "leave"]);
    let rows = screen.rows();
    // `done` lands on the erased row and is scrolled up one row by its
    // own newline; the frame goes up with it.
    assert_eq!(rows[0], "frame", "{screen}");
    assert_eq!(rows[rows.len() - 2], "done", "{screen}");
    assert_eq!(rows[rows.len() - 1], "", "{screen}");
    assert!(!screen.contains("status"), "{screen}");
}

#[test]
fn leaving_the_alternate_screen_writes_no_erase() {
    let bytes = written(&["enter", "frame", "leave"]);
    assert!(!bytes.contains("\x1b[2K"), "{bytes:?}");
}

#[test]
fn in_place_entering_scrolls_away_what_the_screen_showed() {
    let (_, screen) = after(&["print", "in-place", "enter", "leave"]);
    assert!(!screen.contains("before"), "{screen}");
    // The control: on the alternate screen it stays.
    let (_, screen) = after(&["print", "enter", "leave"]);
    assert!(screen.contains("before"), "{screen}");
}

#[test]
fn without_bracketed_paste_no_paste_mode_is_written() {
    let bytes = written(&["no-paste", "enter", "leave"]);
    assert!(!bytes.contains("2004"), "{bytes:?}");
    assert!(bytes.contains(ALTERNATE_ON), "{bytes:?}");
    assert!(bytes.contains(ALTERNATE_OFF), "{bytes:?}");
}

#[test]
fn configuring_while_entered_applies_from_the_next_enter() {
    // Leaving undoes what entering wrote, whatever was configured since.
    let bytes = written(&["enter", "in-place", "leave", "enter", "leave"]);
    assert_eq!(bytes.matches(ALTERNATE_ON).count(), 1, "{bytes:?}");
    assert_eq!(bytes.matches(ALTERNATE_OFF).count(), 1, "{bytes:?}");
    assert!(
        bytes.find(ALTERNATE_OFF).unwrap() > bytes.find(ALTERNATE_ON).unwrap(),
        "{bytes:?}"
    );
}

#[test]
fn a_panic_in_another_thread_leaves_the_terminal_entered() {
    // A worker's panic that the program survives must not hand the
    // terminal back under it: still raw (keys are not echoed), still on
    // the alternate screen, as the control above.
    let (modes, screen) = after(&["enter", "worker-panic"]);
    assert_eq!(
        modes,
        Modes {
            raw: true,
            alternate_screen: true,
            cursor_visible: false,
            bracketed_paste: true,
        },
        "{screen}"
    );
    assert!(screen.contains("done"), "{screen}");
}

#[test]
fn a_panic_on_the_thread_that_entered_restores_every_mode() {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness = Harness::spawn(fixture, &["enter", "panic"], SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    assert!(!status.success(), "{status:?}\n{screen}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{screen}");
    // The previous hook still runs: the message reaches the main screen.
    assert!(screen.contains("the main thread panics"), "{screen}");
}

/// What a Unix is sent is in `panic_in_a_frame.rs`.
#[test]
fn a_panic_in_a_frame_restores_every_mode() {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let steps = &["enter", "frame-panic"];
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    assert!(!status.success(), "{status:?}\n{screen}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{screen}");
    assert!(screen.contains("panics in a frame"), "{screen}");
}

#[test]
fn a_main_thread_panic_after_a_worker_panic_still_restores_every_mode() {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let steps = &["enter", "worker-panic", "panic"];
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let screen = harness.screen();
    assert!(!status.success(), "{status:?}\n{screen}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{screen}");
}
