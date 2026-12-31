//! What the terminal sent and nobody read is gone after
//! [`pathlamp_term::input::discard`]: the shell does not get it. The test
//! binary runs itself in a pseudo-terminal of its own.
#![cfg(unix)]

use std::time::Duration;

use pathlamp_platform::tty;
use pathlamp_ptytest::{Harness, Options, Size};

/// Set in the process that is in the pseudo-terminal.
const CHILD: &str = "PATHLAMP_TERM_TEST_DISCARD";

const TIMEOUT: Duration = Duration::from_secs(20);

/// Says `ready`, waits for input that it does not read, discards it and
/// says whether any is left.
fn discard_what_was_typed() {
    let _raw = tty::raw_mode().unwrap();
    let device = tty::open_input().unwrap();
    println!("ready\r");
    assert!(device.wait(TIMEOUT).unwrap(), "nothing was typed");
    pathlamp_term::input::discard().unwrap();
    let left = device.wait(Duration::ZERO).unwrap();
    println!("left to read: {left}\r");
}

#[test]
fn what_was_typed_and_not_read_is_thrown_away() {
    if std::env::var_os(CHILD).is_some() {
        discard_what_was_typed();
        return;
    }
    let test = "what_was_typed_and_not_read_is_thrown_away";
    let script = format!("{CHILD}=1 exec \"$0\" --exact {test} --nocapture");
    let binary = std::env::current_exe().unwrap();
    let arguments = ["-c", &script, binary.to_str().unwrap()];
    let size = Size { cols: 80, rows: 24 };
    let shell = std::path::Path::new("/bin/sh");
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(shell, &arguments, size, options).unwrap();
    harness.wait_for(|s| s.contains("ready"), TIMEOUT).unwrap();
    harness.send_raw(b"typed ahead\r").unwrap();
    let screen = harness
        .wait_for(
            // The whole answer: the line may be seen half written.
            |s| s.contains("left to read: true") || s.contains("left to read: false"),
            TIMEOUT,
        )
        .unwrap();
    assert!(screen.contains("left to read: false"), "{screen}");
}
