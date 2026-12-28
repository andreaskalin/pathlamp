//! A signal that ends the process while its other threads use the
//! terminal, through the `pathlamp-term-fixture` binary. What ends it on
//! Windows, an event of the console, takes the same path.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// The fixture after `steps`, which `SIGTERM` ended with every mode
/// given back.
#[track_caller]
fn ended(steps: &[&str]) -> Harness {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 143, "{steps:?}\n{}", harness.screen());
    assert_eq!(harness.modes().unwrap(), RESTORED, "{steps:?}");
    harness
}

/// On every system, for less time than the limit of the end. That one which
/// takes something all the time is waited for longer is seen with a slow
/// terminal, in the tests of the binary (`stuck_terminal`).
#[test]
fn a_frame_the_terminal_is_slow_to_take_is_waited_for_and_everything_given_back() {
    let harness = ended(&["mouse", "title-allow", "enter", "held-frame=500"]);
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(output.contains("held frame over"), "{output:?}");
}

/// Where the end has a limit, as on Windows.
#[test]
fn a_frame_that_never_ends_does_not_keep_the_terminal_from_being_given_back() {
    let harness = ended(&["mouse", "title-allow", "enter", "limit=200", "stuck-frame"]);
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    for off in ["\x1b[?1006l\x1b[?1002l\x1b[?1000l", "\x1b[23;2t"] {
        assert!(output.contains(off), "no {off:?} in {output:?}");
    }
}

/// The fixture's main thread went on to the step after `slow-end`, and
/// did not come back from it.
#[track_caller]
fn assert_stayed_in_the_last_step(harness: &Harness) {
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(output.contains("going on"), "it did not run: {output:?}");
    assert!(!output.contains("done"), "{output:?}");
}

/// What the terminal was sent, once the frame the forced end did not wait
/// for has ended and the viewer went on.
fn forced_and_gone_on() -> String {
    let harness = ended(&[
        "mouse",
        "title-allow",
        "enter",
        "worker-panic",
        "limit=200",
        "held-frame=600",
    ]);
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(output.contains("used it all"), "it did not run: {output:?}");
    output
}

#[test]
fn nothing_uses_the_terminal_any_more_once_it_was_forced_back() {
    let output = forced_and_gone_on();
    for late in ["held frame over", "late frame", "late title", "\x1b]52;"] {
        assert!(!output.contains(late), "{late:?} in {output:?}");
    }
    let on = output.matches("\x1b[?1000h").count();
    assert_eq!(on, 1, "the mouse is reported again: {output:?}");
}

/// The frame may have written after the terminal was forced back.
#[test]
fn a_forced_terminal_is_given_back_once_more_when_the_frame_is_over() {
    let output = forced_and_gone_on();
    let left = output.matches("\x1b[?1049l").count();
    assert_eq!(left, 2, "{output:?}");
    let popped = output.matches("\x1b[23;2t").count();
    assert_eq!(
        popped, 1,
        "the reader's own title is popped once: {output:?}"
    );
}

#[test]
fn the_messages_kept_of_panics_are_written_after_a_forced_end() {
    let output = forced_and_gone_on();
    let left = output.find("\x1b[?1049l").unwrap();
    let message = output.find("a worker panics");
    assert!(message.is_some_and(|at| at > left), "{output:?}");
}

#[test]
fn a_restore_that_is_overtaken_by_the_forced_end_does_not_pop_the_title_again() {
    let harness = ended(&["title-allow", "enter", "limit=200", "held-output=600"]);
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    let popped = output.matches("\x1b[23;2t").count();
    assert_eq!(popped, 1, "{output:?}");
}

/// As the viewer does when the program it waited for ended as well.
#[test]
fn a_terminal_given_back_for_the_end_is_not_taken_again() {
    let harness = ended(&["enter", "slow-end", "enter"]);
    assert_stayed_in_the_last_step(&harness);
}

/// The exit status is that of the signal, whatever ends meanwhile.
#[test]
fn a_thread_that_leaves_during_the_end_does_not_end_the_process_first() {
    let harness = ended(&["enter", "slow-end", "leave"]);
    assert_stayed_in_the_last_step(&harness);
}
