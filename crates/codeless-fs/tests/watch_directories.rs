//! Files in one directory share one directory watch, which ends with the
//! last of them.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use codeless_fs::Watcher;

fn scratch() -> PathBuf {
    let dir = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-fs-watch-dirs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_directory_is_watched_until_its_last_file_is_unwatched() {
    let dir = scratch();
    let (a, b) = (dir.join("a.md"), dir.join("b.md"));
    fs::write(&a, "a\n").unwrap();
    fs::write(&b, "b\n").unwrap();
    let (tx, rx) = mpsc::channel();
    let mut watcher = Watcher::new(move |changed| {
        let _ = tx.send(changed);
    })
    .unwrap();
    assert_eq!(watcher.watched_directories(), 0);
    watcher.watch(&a).unwrap();
    watcher.watch(&b).unwrap();
    assert_eq!(watcher.watched_directories(), 1);

    watcher.unwatch(&a);
    assert_eq!(watcher.watched_directories(), 1);
    fs::write(&b, "b2\n").unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(10)).unwrap(),
        vec![b.clone()]
    );

    // Not watched: nothing changes.
    watcher.unwatch(&a);
    watcher.unwatch(&dir.join("never.md"));
    assert_eq!(watcher.watched_directories(), 1);

    watcher.unwatch(&b);
    assert_eq!(watcher.watched_directories(), 0);
}
