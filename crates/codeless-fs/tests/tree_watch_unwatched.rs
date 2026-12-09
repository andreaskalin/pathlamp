//! `TreeWatcher::unwatched` says why part of the tree is not watched:
//! a directory the process may not read cannot be watched.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use codeless_fs::TreeWatcher;

/// Makes the directory removable again, also when an assertion fails.
struct Restore(std::path::PathBuf);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn a_directory_that_cannot_be_watched_is_the_reason_unwatched_gives() {
    let tmp = tempfile::Builder::new()
        .prefix("codeless-fs-tree-locked-")
        .tempdir()
        .unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let locked = root.join("locked");
    fs::create_dir_all(&locked).unwrap();
    let _restore = Restore(locked.clone());
    fs::create_dir_all(root.join("open")).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_ok() {
        // Permissions do not bind this process (root).
        return;
    }

    let watcher = TreeWatcher::new(&root, |_| {}).unwrap();
    let began = Instant::now();
    while watcher.is_scanning() {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "the first walk did not end"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let reason = watcher.unwatched().expect("a reason");
    assert!(reason.contains("locked"), "{reason}");
    drop(watcher);

    let watcher = TreeWatcher::new(&root.join("open"), |_| {}).unwrap();
    let began = Instant::now();
    while watcher.is_scanning() {
        assert!(began.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        watcher.unwatched(),
        None,
        "everything under open is watched"
    );
    drop(watcher);
}
