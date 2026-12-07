//! Dropping a `TreeWatcher` ends its thread, and waits for it.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use codeless_fs::TreeWatcher;

/// Dropped with the watcher's thread, a little after it ends.
struct Slow(Arc<AtomicBool>);

impl Drop for Slow {
    fn drop(&mut self) {
        std::thread::sleep(Duration::from_millis(200));
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn dropping_a_tree_watcher_ends_its_thread_and_waits_for_it() {
    let root = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-fs-tree-drop-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let ended = Arc::new(AtomicBool::new(false));
    let slow = Slow(Arc::clone(&ended));
    let watcher = TreeWatcher::new(&root, move |_| {
        let _ = &slow;
    })
    .unwrap();
    let began = Instant::now();
    while watcher.is_scanning() {
        assert!(began.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!ended.load(Ordering::SeqCst), "the thread is running");
    drop(watcher);
    assert!(
        ended.load(Ordering::SeqCst),
        "dropping the watcher waits for its thread to end"
    );
    let _ = fs::remove_dir_all(&root);
}
