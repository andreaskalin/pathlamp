//! Leaving a terminal that was never entered writes nothing, and so does
//! not wait for one who holds the output. One test only: it holds the
//! process's standard output.

use std::io;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pathlamp_term::lifecycle;

#[test]
fn leaving_what_was_never_entered_does_not_wait_for_the_output() {
    let output = io::stdout().lock();
    let (left, has_left) = mpsc::channel();
    thread::spawn(move || left.send(lifecycle::leave().is_ok()));
    let left = has_left.recv_timeout(Duration::from_secs(20));
    drop(output);
    assert_eq!(left, Ok(true));
}
