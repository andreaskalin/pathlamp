//! A session given a change poster watches the files it opens: a change
//! on disk, debounced, is posted as the path of the document, which the
//! main loop turns into a `doc.reload`. Real watcher, temporary files,
//! generous timeouts; the settle windows only bound what must not
//! happen.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use pathlamp_core::Session;
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(700);

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-reload-watch-{name}-"))
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    (temp, dir)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A session with a poster that sends on the channel returned, and a
/// file opened in it.
fn watched(name: &str) -> (tempfile::TempDir, Session, String, Receiver<String>) {
    let (temp, dir) = scratch(name);
    let file = dir.join("a.md");
    fs::write(&file, "# A\n\nfirst\n").unwrap();
    let path = file.to_str().unwrap().to_owned();
    let (tx, rx) = mpsc::channel();
    let mut session = Session::new();
    session.set_change_poster(move |changed| {
        let _ = tx.send(changed);
    });
    call(&mut session, "doc.open", json!({"path": path}));
    (temp, session, path, rx)
}

fn posted(rx: &Receiver<String>, what: &str) -> String {
    rx.recv_timeout(WAIT)
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

fn quiet(rx: &Receiver<String>, what: &str) {
    if let Ok(path) = rx.recv_timeout(SETTLE) {
        panic!("{what}: unexpected post of {path}");
    }
}

fn revision(session: &mut Session, path: &str) -> u64 {
    call(session, "doc.info", json!({"path": path}))["revision"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_rewrite_of_an_opened_file_posts_its_path_and_a_posted_reload_bumps_the_revision() {
    let (_dir, mut session, path, rx) = watched("rewrite");
    let before = revision(&mut session, &path);
    quiet(&rx, "opening alone changes nothing");
    fs::write(&path, "# A\n\nsecond\n\nthird\n").unwrap();
    assert_eq!(posted(&rx, "the rewrite"), path);
    // What the main loop does with the post.
    let info = call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(info["revision"].as_u64().unwrap(), before + 1);
    assert_eq!(info["blocks"], 3);
}

/// Which windows the three writes fall in is up to the scheduler: a
/// loaded run may split them across two, and two posts are then right.
/// That they make one post per window is the debounce rule, tested by
/// construction in `pathlamp-fs` (`coalesce`). What holds whatever the
/// windows: at least one post, and a write after a pause past the
/// window posts again.
#[test]
fn three_rapid_writes_post_and_a_later_write_posts_again() {
    let (_dir, _session, path, rx) = watched("rapid");
    for n in 1..=3 {
        fs::write(&path, format!("# A\n\nwrite {n}\n")).unwrap();
    }
    assert_eq!(posted(&rx, "the three writes"), path);
    // Let any post of a second window arrive.
    while rx.recv_timeout(SETTLE).is_ok() {}
    fs::write(&path, "# A\n\nlater\n").unwrap();
    assert_eq!(posted(&rx, "the write after the window"), path);
}

#[test]
fn opening_a_file_twice_watches_it_once() {
    let (_dir, mut session, path, rx) = watched("twice");
    call(&mut session, "doc.open", json!({"path": path}));
    fs::write(&path, "# A\n\nchanged\n").unwrap();
    assert_eq!(posted(&rx, "the rewrite"), path);
    quiet(&rx, "one change posted more than once");
}

#[test]
fn closing_a_document_stops_the_watch() {
    let (_dir, mut session, path, rx) = watched("close");
    call(&mut session, "doc.close", json!({"path": path}));
    fs::write(&path, "# A\n\nafter the close\n").unwrap();
    quiet(&rx, "a closed document's file changed");
}

#[test]
fn a_file_deleted_and_created_again_posts_after_the_creation() {
    let (_dir, _session, path, rx) = watched("recreate");
    fs::remove_file(&path).unwrap();
    // Whether the deletion itself posts is not pinned: a reload of it
    // fails and leaves the document as it was.
    while rx.recv_timeout(SETTLE).is_ok() {}
    fs::write(&path, "# A\n\nback\n").unwrap();
    assert_eq!(posted(&rx, "the re-creation"), path);
}

#[test]
fn an_atomic_rename_save_posts_each_time() {
    let (_dir, _session, path, rx) = watched("rename");
    let dir = PathBuf::from(&path).parent().unwrap().to_owned();
    for n in 0..2 {
        let temp = dir.join(format!(".a.md.{n}.tmp"));
        fs::write(&temp, format!("# A\n\nsave {n}\n")).unwrap();
        fs::rename(&temp, &path).unwrap();
        assert_eq!(posted(&rx, "the renamed save"), path);
        quiet(&rx, "the save made more than one post");
    }
}

#[test]
fn a_directory_document_is_not_watched() {
    let (_dir, dir) = scratch("dir");
    let (tx, rx) = mpsc::channel();
    let mut session = Session::new();
    session.set_change_poster(move |changed| {
        let _ = tx.send(changed);
    });
    call(&mut session, "doc.open", json!({"path": dir}));
    fs::write(dir.join("new.md"), "# New\n").unwrap();
    quiet(&rx, "a directory's contents changed");
}
