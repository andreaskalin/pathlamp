//! A bare file name is in the current directory. The test changes the
//! process's current directory, so it is the only one in this file.

use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use codeless_fs::Watcher;

#[test]
fn a_bare_file_name_watches_the_current_directory() {
    let dir = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-fs-watch-bare-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut watcher = Watcher::new(move |changed| {
        let _ = tx.send(changed);
    })
    .unwrap();
    watcher.watch(Path::new("notes.md")).unwrap();
    fs::write("notes.md", "here\n").unwrap();
    let changed = rx.recv_timeout(Duration::from_secs(10)).expect("a report");
    assert_eq!(changed.len(), 1);
    assert!(changed[0].ends_with("notes.md"), "{changed:?}");
}
