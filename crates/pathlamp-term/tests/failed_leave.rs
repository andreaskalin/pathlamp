//! A leave that fails, and what comes after it, through the
//! `pathlamp-term-fixture` binary. The failures are injected.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const ENTER: &str = "\x1b[?1049h";
const LEAVE: &str = "\x1b[?1049l";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1002l\x1b[?1000l";

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// What the fixture wrote in `steps`, which it got through with every mode
/// given back.
#[track_caller]
fn ran(steps: &[&str]) -> String {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert_eq!(status.exit_code(), 0, "{steps:?}: {output:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{steps:?}: {output:?}");
    output
}

#[test]
fn a_leave_after_one_that_could_not_write_writes_it_then() {
    let output = ran(&["enter", "fail-writing", "failing-leave", "leave"]);
    assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
}

/// Raw mode alone is left: what is written already is not written again.
#[test]
fn a_leave_after_one_that_left_raw_mode_on_switches_it_off() {
    let output = ran(&["enter", "fail-raw-mode", "failing-leave", "leave"]);
    assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
}

#[test]
fn guard_a_leave_after_one_that_did_not_fail_writes_nothing() {
    let output = ran(&["in-place", "enter", "leave", "print", "leave"]);
    let (_, after) = output.split_once("before").unwrap();
    assert_eq!(after.trim(), "done", "{output:?}");
}

/// The alternate screen is not to be entered twice: a terminal may keep it
/// as the shell's then.
#[test]
fn an_enter_after_a_leave_that_could_not_write_undoes_what_is_left_first() {
    let steps = ["enter", "fail-writing", "failing-leave", "enter", "leave"];
    let output = ran(&steps);
    let switches: Vec<&str> = output
        .match_indices("\x1b[?1049")
        .map(|(at, _)| &output[at..at + ENTER.len()])
        .collect();
    assert_eq!(switches, [ENTER, LEAVE, ENTER, LEAVE], "{output:?}");
}

/// What was written is not written again, over what the shell has there since.
#[test]
fn a_mouse_that_could_not_be_switched_off_is_all_the_next_leave_writes() {
    let steps = ["mouse", "enter", "fail-mouse-off", "failing-leave"];
    let steps = [&steps[..], &["print", "leave"]].concat();
    let output = ran(&steps);
    assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
    let (_, after) = output.split_once("before").unwrap();
    assert!(after.contains(MOUSE_OFF), "{output:?}");
    for written in [LEAVE, "\x1b[?2004l", "\x1b[?25h"] {
        assert!(!after.contains(written), "{written:?}: {output:?}");
    }
}

/// In place, to write it again would erase a line of the shell's.
#[test]
fn a_next_leave_in_place_does_not_erase_the_last_row_again() {
    let steps = ["in-place", "mouse", "enter", "fail-mouse-off"];
    let steps = [&steps[..], &["failing-leave", "print", "leave"]].concat();
    let output = ran(&steps);
    let (_, after) = output.split_once("before").unwrap();
    assert!(!after.contains("\x1b[2K"), "{output:?}");
}

/// The alternate screen is left once for each time it was entered.
#[test]
fn an_enter_after_a_leave_that_left_the_screen_does_not_leave_it_again() {
    let steps = ["mouse", "enter", "fail-mouse-off", "failing-leave"];
    let steps = [&steps[..], &["enter", "leave"]].concat();
    let output = ran(&steps);
    let switches: Vec<&str> = output
        .match_indices("\x1b[?1049")
        .map(|(at, _)| &output[at..at + ENTER.len()])
        .collect();
    assert_eq!(switches, [ENTER, LEAVE, ENTER, LEAVE], "{output:?}");
}
