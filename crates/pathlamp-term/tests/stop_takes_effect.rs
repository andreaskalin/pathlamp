//! `signals::stop_process_group`, called by a thread that is not the main
//! one, as the signal thread does for `SIGTSTP`, through the
//! `pathlamp-term-fixture` binary.
#![cfg(unix)]

use std::path::Path;
use std::thread;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Signal, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The system may deliver the signal to another thread, and a call that has
/// returned by then lets its caller go on, take the terminal again for
/// example, before the process is stopped.
#[test]
fn it_does_not_return_before_the_process_was_stopped_and_continued() {
    const TIMES: usize = 100;
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let steps = format!("stops={TIMES}");
    let harness = Harness::spawn(fixture, &[&steps], SIZE, Options::default()).unwrap();
    let mut early = 0;
    for time in 1..=TIMES {
        harness.wait_stopped(TIMEOUT).unwrap();
        // What it wrote before the stop is on its way at most.
        thread::sleep(Duration::from_millis(1));
        let goes_on = format!("goes on {time}.");
        let has_gone_on = |output: &[u8]| String::from_utf8_lossy(output).contains(&goes_on);
        early += usize::from(has_gone_on(&harness.output()));
        harness.signal(Signal::Cont).unwrap();
        harness.wait_for_output(has_gone_on, TIMEOUT).unwrap();
    }
    assert_eq!(early, 0, "of {TIMES} returned before the stop");
}
