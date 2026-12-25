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

/// As the viewer does when the program it waited for ended as well.
#[test]
fn a_terminal_given_back_for_the_end_is_not_taken_again() {
    let harness = ended(&["enter", "slow-end", "enter"]);
    assert!(!harness.screen().contains("done"), "{}", harness.screen());
}

/// The exit status is that of the signal, whatever ends meanwhile.
#[test]
fn a_thread_that_leaves_during_the_end_does_not_end_the_process_first() {
    let harness = ended(&["enter", "slow-end", "leave"]);
    assert!(!harness.screen().contains("done"), "{}", harness.screen());
}
