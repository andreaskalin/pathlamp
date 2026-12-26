//! A panic while a frame is drawn, which holds the lock of the terminal,
//! in a real pseudo-terminal through the `pathlamp-term-fixture` binary
//! (story panic-in-a-frame). The same in a turn of sending pictures is
//! in `picture_output/ends.rs`; a panic outside a frame is in
//! `lifecycle.rs` and `panic_message.rs`.
//!
//! A Windows console writes sequences of its own, so what is read here
//! byte by byte is read on a Unix.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

/// Only so that a hook that waits for its own thread fails the test: every
/// wait ends as soon as the fixture does.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &str = "\x1b[?1049l";

/// The fixture after `steps`, which ended with `status`.
#[track_caller]
fn ended(steps: &[&str], status: u32) -> Harness {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let exit = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(exit.exit_code(), status, "{steps:?}\n{}", harness.screen());
    harness
}

fn output(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

// Another thread: the program survives it, and so does the frame.

#[test]
fn a_panic_on_another_thread_in_a_frame_lets_it_and_the_next_one_be_drawn() {
    let harness = ended(&["enter", "frame-worker-panic", "text-frame", "leave"], 0);
    let output = output(&harness);
    let (session, after) = output.split_once(LEAVE).unwrap();
    for drawn in ["the frame begins", "the frame goes on", "text only"] {
        assert!(session.contains(drawn), "no {drawn:?} in {session:?}");
    }
    assert!(!session.contains("a worker panics"), "{session:?}");
    assert_eq!(after.matches("a worker panics").count(), 1, "{after:?}");
}

#[test]
fn a_panic_on_another_thread_in_a_frame_leaves_the_terminal_entered() {
    let harness = ended(&["enter", "frame-worker-panic"], 0);
    let entered = Modes {
        raw: true,
        alternate_screen: true,
        cursor_visible: false,
        bracketed_paste: true,
    };
    assert_eq!(harness.modes().unwrap(), entered, "{}", harness.screen());
    let output = output(&harness);
    assert!(!output.contains("a worker panics"), "{output:?}");
}
