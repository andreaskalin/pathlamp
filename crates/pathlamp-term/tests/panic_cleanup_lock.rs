//! A panicking thread runs the cleanups registered with
//! `lifecycle::on_panic` even while another thread's panic hook is
//! running them at the same moment (story viewer-panic-test-race).
//!
//! The timing is made certain with channels: a second cleanup blocks
//! while the thread named `holder` panics, so that thread's hook is
//! inside the cleanups when the thread named `panicker` panics. Every
//! wait is bounded, so a hook that deadlocks fails the test instead of
//! hanging it.

use std::sync::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_term::lifecycle;

const TIMEOUT: Duration = Duration::from_secs(5);

/// Whether the current thread is the one named `name`.
fn on_thread(name: &str) -> bool {
    thread::current().name() == Some(name)
}

#[test]
fn a_panicking_thread_runs_its_cleanups_while_another_threads_hook_runs_them() {
    // The holder's cleanup tells it is running, then waits to be let go.
    let (inside_tx, inside_rx) = mpsc::channel::<()>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let inside_tx = Mutex::new(inside_tx);
    let go_rx = Mutex::new(go_rx);
    lifecycle::on_panic(move || {
        if on_thread("holder") {
            let _ = inside_tx.lock().unwrap().send(());
            // Longer than the test waits for the panicker: a hook that
            // waits for this one fails the test before it is let go.
            let _ = go_rx.lock().unwrap().recv_timeout(2 * TIMEOUT);
        }
    });
    // The panicker's own cleanup tells it ran.
    let (ran_tx, ran_rx) = mpsc::channel::<()>();
    let ran_tx = Mutex::new(ran_tx);
    lifecycle::on_panic(move || {
        if on_thread("panicker") {
            let _ = ran_tx.lock().unwrap().send(());
        }
    });

    let holder = thread::Builder::new()
        .name("holder".into())
        .spawn(|| panic!("a job panics"))
        .unwrap();
    inside_rx
        .recv_timeout(TIMEOUT)
        .expect("the holder's hook did not run its cleanups");

    let panicker = thread::Builder::new()
        .name("panicker".into())
        .spawn(|| panic!("the viewer panics"))
        .unwrap();
    // The panicker's hook has run once its thread is finished; a hook
    // that waits for the holder's cannot finish before the deadline.
    let deadline = Instant::now() + TIMEOUT;
    let ran = loop {
        match ran_rx.recv_timeout(Duration::from_millis(10)) {
            Ok(()) => break true,
            Err(RecvTimeoutError::Disconnected) => break false,
            Err(RecvTimeoutError::Timeout) => {
                if panicker.is_finished() {
                    break ran_rx.try_recv().is_ok();
                }
                if Instant::now() >= deadline {
                    break false;
                }
            }
        }
    };

    go_tx.send(()).unwrap();
    assert!(holder.join().is_err(), "the holder did not panic");
    assert!(
        ran,
        "the panicking thread did not run its cleanup while another thread's hook ran them"
    );
    assert!(panicker.join().is_err(), "the panicker did not panic");
}
