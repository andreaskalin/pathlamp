//! What happens after a panic gave the terminal back past its lock, while
//! the process has not ended yet, through the `pathlamp-term-fixture`
//! binary. That it is given back is in `panic_in_a_frame.rs`.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &str = "\x1b[?1049l";

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

fn start(steps: &[&str]) -> Harness {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap()
}

/// Waits until `done` holds for all that was written.
#[track_caller]
fn wait(harness: &Harness, done: impl Fn(&str) -> bool) {
    let found = |output: &[u8]| done(&String::from_utf8_lossy(output));
    harness.wait_for_output(found, TIMEOUT).unwrap();
}

fn output(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// What the frame had left in the buffer of standard output before that is
/// written, as at the end by a signal, and the terminal is given back once
/// more after it.
#[test]
fn what_a_frame_draws_after_the_terminal_was_given_back_past_it_is_not_written() {
    let steps = ["panic-limit=100", "enter", "panic-beside-a-late-frame"];
    let harness = start(&steps);
    wait(&harness, |output| {
        output.contains("it is over") && output.matches(LEAVE).count() == 2
    });
    harness.send_raw(b"\r").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = output(&harness);
    assert_eq!(status.exit_code(), 101, "{output:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
    assert!(!output.contains("the other frame ends"), "{output:?}");
    let (_, after) = output.rsplit_once(LEAVE).unwrap();
    assert!(!after.contains("the other frame"), "{output:?}");
    assert!(after.contains("panics beside another"), "{output:?}");
}

/// Nobody could give it back again: it counts as not entered for good.
#[test]
fn a_terminal_given_back_past_the_lock_is_not_entered_again() {
    let harness = start(&["enter", "caught-frame-panic", "enter"]);
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = output(&harness);
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
    assert_eq!(status.exit_code(), 1, "{output:?}");
    assert_eq!(output.matches("\x1b[?1049h").count(), 1, "{output:?}");
}

/// The lock is free here, and the terminal the shell's already.
#[test]
fn a_resume_after_a_panic_while_suspended_does_not_take_the_terminal_again() {
    let harness = start(&["enter", "suspended-panic"]);
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = output(&harness);
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
    assert_eq!(status.exit_code(), 0, "{output:?}");
    assert_eq!(output.matches("\x1b[?1049h").count(), 1, "{output:?}");
    let (_, after) = output.split_once(LEAVE).unwrap();
    assert!(after.contains("panics suspended"), "{output:?}");
}

// A signal that ends the process at the same time.

/// Whichever of the two ends the process, both have the message on the
/// shell's screen: the signal waits for the lock of the thread that panics.
#[test]
fn guard_a_signal_in_the_hook_of_a_panic_does_not_give_the_terminal_back_again() {
    for panic in ["frame-panic", "panic-beside-a-stuck-frame"] {
        let harness = start(&["title-allow", "enter", "signal-in-panic", panic]);
        let status = harness.wait_exit(TIMEOUT).unwrap();
        let output = output(&harness);
        assert!([101, 143].contains(&status.exit_code()), "{status:?}");
        assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
        assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
        assert_eq!(output.matches("\x1b[23;2t").count(), 1, "{output:?}");
        let (_, after) = output.split_once(LEAVE).unwrap();
        assert!(after.contains("the main thread panics"), "{output:?}");
    }
}

/// The status is that of the signal.
#[test]
fn guard_a_panic_in_a_frame_during_the_end_does_not_give_the_terminal_back_again() {
    let harness = start(&["title-allow", "enter", "limit=200", "panic-in-the-end"]);
    wait(&harness, |output| output.contains("panics in the end"));
    harness.send_raw(b"\r").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = output(&harness);
    assert_eq!(status.exit_code(), 143, "{output:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
    assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
    assert_eq!(output.matches("\x1b[23;2t").count(), 1, "{output:?}");
}
