//! A watch given the stamp of what was read reports a change made since:
//! a write between the read and the watch is not lost (inotify starts
//! after it) nor dropped as stale (FSEvents delivers it late). Real
//! watcher, temporary files, generous timeouts.

use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use pathlamp_fs::{Read, Watcher, stamp_of};

const WAIT: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(700);

fn watcher() -> (Watcher, mpsc::Receiver<Vec<std::path::PathBuf>>) {
    let (tx, rx) = mpsc::channel();
    let watcher = Watcher::new(move |changed| {
        let _ = tx.send(changed);
    })
    .unwrap();
    (watcher, rx)
}

fn file(name: &str, content: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-watch-as-read-{name}-"))
        .tempdir()
        .unwrap();
    let path = fs::canonicalize(temp.path()).unwrap().join("a.md");
    fs::write(&path, content).unwrap();
    (temp, path)
}

/// What a read of the file as it is now gives.
fn read_of(path: &std::path::Path) -> Read {
    let began = std::time::SystemTime::now();
    let stamp = stamp_of(path).unwrap();
    Read::of(stamp, &fs::read(path).unwrap(), began)
}

#[test]
fn a_file_changed_since_it_was_read_is_reported_at_once() {
    let (_dir, path) = file("changed", "first\n");
    let read = read_of(&path);
    fs::write(&path, "first and then some\n").unwrap();
    let (mut watcher, rx) = watcher();
    watcher.watch_as_read(&path, read).unwrap();
    let changed = rx
        .recv_timeout(WAIT)
        .expect("the change since the read was not reported");
    assert_eq!(changed, vec![path]);
}

#[test]
fn a_file_unchanged_since_it_was_read_is_not_reported() {
    let (_dir, path) = file("unchanged", "first\n");
    let read = read_of(&path);
    let (mut watcher, rx) = watcher();
    watcher.watch_as_read(&path, read).unwrap();
    assert!(rx.recv_timeout(SETTLE).is_err(), "a report with no change");
}

#[test]
fn a_later_write_is_reported_after_a_watch_as_read() {
    let (_dir, path) = file("later", "first\n");
    let read = read_of(&path);
    let (mut watcher, rx) = watcher();
    watcher.watch_as_read(&path, read).unwrap();
    fs::write(&path, "second, longer\n").unwrap();
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), vec![path]);
}

/// A same-size rewrite within one modification-time tick of the read
/// leaves the stamp as it was: only the content tells (a racy read).
#[test]
fn a_same_size_rewrite_within_the_tick_of_a_racy_read_is_reported() {
    let (_dir, path) = file("racy", "first\n");
    let read = read_of(&path);
    assert!(read.racy, "a file just written is racy");
    fs::write(&path, "other\n").unwrap();
    let (mut watcher, rx) = watcher();
    watcher.watch_as_read(&path, read).unwrap();
    let changed = rx
        .recv_timeout(WAIT)
        .expect("the same-size rewrite after the read was not reported");
    assert_eq!(changed, vec![path]);
}
