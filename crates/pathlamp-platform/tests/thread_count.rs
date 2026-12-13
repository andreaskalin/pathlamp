//! The process's thread count. Alone in its test binary: another test
//! running beside it would change the count.
#![cfg(target_os = "linux")]

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::host::thread_count;

/// The thread count once it is `expected`, or the last count read when
/// it is not within a few seconds: a joined thread can stay listed for
/// a moment after the join returns.
fn settled_count(expected: usize) -> usize {
    let give_up = Instant::now() + Duration::from_secs(5);
    loop {
        let count = thread_count().expect("Linux counts threads");
        if count == expected || Instant::now() >= give_up {
            return count;
        }
        thread::yield_now();
    }
}

#[test]
fn a_started_thread_is_counted_and_an_ended_one_is_not() {
    let before = thread_count().expect("Linux counts threads");
    assert!(before >= 1);
    let (started, running) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let thread = thread::spawn(move || {
        started.send(()).unwrap();
        let _ = released.recv();
    });
    running.recv().unwrap();
    assert_eq!(thread_count(), Some(before + 1));
    release.send(()).unwrap();
    thread.join().unwrap();
    assert_eq!(settled_count(before), before);
}
