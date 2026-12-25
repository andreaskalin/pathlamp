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

/// On a Unix, whatever time it takes: a terminal that is not read would
/// not take what gives it back either.
#[test]
fn a_frame_the_terminal_is_slow_to_take_is_waited_for_and_everything_given_back() {
    let harness = ended(&["mouse", "title-allow", "enter", "held-frame=4000"]);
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
