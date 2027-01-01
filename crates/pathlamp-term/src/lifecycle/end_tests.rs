//! What the end of the process and a picture's turn go by, in the parts
//! that a test cannot reach from outside without a race.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::signals::EndLimit;

use super::{FOR_AN_END, LOOK, is_done_in, is_to_end_soon, is_wished_for, wish};

/// A chunk of a picture is not sent while this holds.
#[test]
fn a_wish_for_the_lock_is_seen_while_it_lives() {
    let _wish = wish();
    assert!(is_wished_for());
}

/// A signal that came with the `SIGCONT` may be received a little later,
/// so nothing is written before this has waited for it.
#[test]
fn an_end_is_waited_for_all_the_time_before_the_terminal_is_taken() {
    let start = Instant::now();
    assert!(!is_to_end_soon());
    let waited = start.elapsed();
    assert!(waited >= FOR_AN_END, "only {waited:?}");
}

#[test]
fn nothing_is_waited_for_once_the_limit_of_the_end_is_over() {
    let (done, wait) = mpsc::channel();
    done.send(()).unwrap();
    let none = EndLimit {
        time: Duration::ZERO,
        begins_again: false,
    };
    assert!(!is_done_in(none, &wait));
}

#[test]
fn the_longest_limit_of_the_end_is_waited_out() {
    let (done, wait) = mpsc::channel();
    let work = thread::spawn(move || {
        thread::sleep(3 * LOOK);
        done.send(())
    });
    let longest = EndLimit {
        time: Duration::MAX,
        begins_again: false,
    };
    assert!(is_done_in(longest, &wait));
    work.join().unwrap().unwrap();
}
