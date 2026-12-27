//! A file that is a named pipe when its watch begins: the change is reported
//! and the pipe is not opened, though its stamp is that of the file read
//! and only a look at the content could tell a racy read from it. An open
//! would hold the watcher's thread for ever, for nobody writes to the
//! pipe (story process-substitution-opens).
#![cfg(unix)]

use std::fs::{self, File, OpenOptions};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use pathlamp_fs::{Read, Watcher, stamp_of};

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn a_file_replaced_by_a_pipe_of_its_stamp_is_reported_and_not_opened() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-watch-pipe-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    let (path, beside, pipe) = (dir.join("a.md"), dir.join("b.md"), dir.join("new"));
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    fs::write(&beside, "beside\n").unwrap();

    // Empty, as long as a pipe is, and just written: a racy read.
    let began = SystemTime::now();
    fs::write(&path, "").unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let read = Read::of(stamp_of(&path).unwrap(), b"", began);
    assert!(read.racy, "a file just written is racy");
    set_modified(&pipe, modified);
    assert_eq!(stamp_of(&pipe), stamp_of(&path));
    // Before the watch, so that the look and the exchange do not race.
    fs::rename(&pipe, &path).unwrap();

    let (sender, reports) = mpsc::channel();
    let mut watcher = Watcher::new(move |changed| {
        let _ = sender.send(changed);
    })
    .unwrap();
    watcher.watch_as_read(&path, read).unwrap();
    watcher.watch(&beside).unwrap();
    let mut reported: Vec<PathBuf> = Vec::new();
    // Written after, so that a watcher that goes on reports it too.
    fs::write(&beside, "beside, changed\n").unwrap();
    while let Ok(changed) = reports.recv_timeout(WAIT) {
        reported.extend(changed);
        if reported.contains(&path) && reported.contains(&beside) {
            return;
        }
    }
    // Lets a thread that waits in an open of the pipe go, so that the
    // watcher can be dropped.
    let _writer = open_both_ways(&path);
    panic!("only {reported:?} was reported");
}

/// Opened for reading too: that waits for nobody.
fn open_both_ways(pipe: &PathBuf) -> File {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe)
        .unwrap()
}

fn set_modified(pipe: &PathBuf, modified: SystemTime) {
    open_both_ways(pipe).set_modified(modified).unwrap();
}
