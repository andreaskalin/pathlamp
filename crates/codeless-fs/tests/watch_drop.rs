//! Dropping a watcher ends its thread. This file holds one test, so no
//! other test in the process starts threads while it counts.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use codeless_fs::Watcher;

/// Dropped with the watcher's thread, a little after it ends.
struct Slow(Arc<AtomicBool>);

impl Drop for Slow {
    fn drop(&mut self) {
        std::thread::sleep(Duration::from_millis(200));
        self.0.store(true, Ordering::SeqCst);
    }
}

/// The threads of this process, where the platform lists them.
fn threads() -> Option<usize> {
    fs::read_dir("/proc/self/task").ok().map(Iterator::count)
}

#[test]
fn dropping_a_watcher_ends_its_thread() {
    let Some(start) = threads() else {
        return;
    };
    let ended = Arc::new(AtomicBool::new(false));
    let slow = Slow(Arc::clone(&ended));
    let watcher = Watcher::new(move |_| {
        let _ = &slow;
    })
    .unwrap();
    assert!(threads().unwrap() > start, "the watcher has a thread");
    drop(watcher);
    assert!(
        ended.load(Ordering::SeqCst),
        "dropping the watcher waits for its thread to end"
    );
    let until = Instant::now() + Duration::from_secs(10);
    while threads().unwrap() > start && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(threads(), Some(start));
}
