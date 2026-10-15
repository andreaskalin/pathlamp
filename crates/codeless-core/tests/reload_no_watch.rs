//! Without a poster nothing is watched, and no thread is started for it
//! (`codeless run` and the unit tests have none). This file holds one
//! test, so no other test in the process starts threads while it counts.

use std::fs;

use codeless_core::Session;
use serde_json::json;

/// The threads of this process, where the platform lists them.
fn threads() -> Option<usize> {
    fs::read_dir("/proc/self/task").ok().map(Iterator::count)
}

#[test]
fn opening_a_file_starts_a_watcher_thread_only_when_a_poster_is_set() {
    let Some(start) = threads() else {
        return;
    };
    let dir = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-reload-threads-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("plain.md");
    let posted = dir.join("posted.md");
    fs::write(&plain, "# Plain\n").unwrap();
    fs::write(&posted, "# Posted\n").unwrap();

    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({"path": plain}))
        .unwrap();
    fs::write(&plain, "# Plain\n\nchanged\n").unwrap();
    assert_eq!(threads(), Some(start), "no poster, no watcher thread");

    session.set_change_poster(|_| {});
    session
        .dispatch("doc.open", json!({"path": posted}))
        .unwrap();
    assert!(
        threads().unwrap() > start,
        "a poster is set: the watcher has a thread of its own"
    );
}
