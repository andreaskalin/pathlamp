//! A large file that is closed, left for another document, reloaded or
//! changed on the disk while its job runs (release 5,
//! large-file-parsed-beside-the-loop).

mod large_file_common;

use std::fs;

use large_file_common::*;
use pathlamp_core::command::Error;
use serde_json::{Value, json};

fn held(name: &str, text: &str) -> (Project, Reader, String, Value) {
    let project = Project::new();
    let path = project.file(name, text);
    let mut reader = Reader::held();
    let opened = reader.open(&path);
    (project, reader, path, opened)
}

fn none() -> [Value; 0] {
    []
}

#[test]
fn closing_the_file_cancels_its_job_and_nothing_comes_back() {
    let (_project, mut reader, _path, _) = held("big.csv", &csv());
    reader.call("doc.close", json!({}));
    assert_eq!(reader.states(READ), ["cancelled"]);
    reader.events("");
    reader.release();
    reader.turn_often();
    let list = reader.call("doc.list", json!({}));
    assert_eq!(list, json!({"documents": []}));
    assert_eq!(reader.events("doc.reloaded"), none());
}

/// The job of the first opening ends after the second has begun: what it
/// made is of no use to that.
#[test]
fn closed_and_opened_again_only_the_job_of_the_new_opening_counts() {
    let (project, mut reader, path, first) = held("big.csv", &csv());
    reader
        .gate
        .wait_arrived(usize::from(first["job"].is_string()));
    reader.call("doc.close", json!({}));
    project.file("big.csv", &format!("{}last,row,x,1,y\n", csv()));
    let second = reader.open(&path);
    assert_reading(&second);
    assert_ne!(first["job"], second["job"]);
    assert_eq!(reader.states(READ), ["cancelled", "running"]);
    // The cancelled worker goes on alone, and its end is taken in.
    reader.gate.wait_arrived(2);
    reader.gate.release(1);
    reader.turn_often();
    assert_reading(&reader.info(&path));
    reader.events("");
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
    assert_eq!(reader.events("doc.reloaded").len(), 1);
    assert!(reader.document().text.text().ends_with("last,row,x,1,y\n"));
}

/// The document shown is another when the job ends: the file is exchanged
/// all the same, the reader is not moved, and finds the place left again.
#[test]
fn left_for_another_document_the_file_is_exchanged_all_the_same() {
    let (project, mut reader, path, _) = held("big.md", &markdown());
    reader.call("nav.goto", json!({"path": path, "line": 640}));
    reader.call(
        "nav.goto",
        json!({"path": project.path("other.md"), "line": 3}),
    );
    let (location, generation) = (
        reader.session.current_location().cloned(),
        reader.session.generation(),
    );
    reader.events("");
    reader.release();
    assert_whole(&reader.info(&path), "markdown", 2);
    let reloaded = reader.events("doc.reloaded");
    assert_eq!(reloaded, [json!({"path": path, "revision": 2})]);
    assert_eq!(reader.session.current_location().cloned(), location);
    assert_eq!(reader.session.generation(), generation, "nobody moved");
    let back = reader.call("nav.back", json!({}));
    assert_eq!(back["path"], path);
    assert_eq!(back["pos"]["line"], 640);
}

/// What the reader has after a `doc.reload` of the file with a new text at
/// its end, while the job of the old text is held, and when it has ended:
/// that text is taken in first, and then the new one.
#[track_caller]
fn has_the_new_text(reader: &mut Reader, path: &str, opened: &Value, new: &str) {
    reader.turn_often();
    assert_eq!(&reader.info(path), opened);
    assert_eq!(reader.states(READ), ["running"]);
    assert_eq!(reader.events("doc.reloaded"), none());
    reader.release();
    for _ in 0..2 {
        assert_whole(&reader.info(path), "table", 3);
        assert!(reader.document().text.text() == new, "the old text");
        assert_eq!(reader.states(READ), ["done", "done"]);
        reader.turn_often();
    }
    let reloaded = reader.events("doc.reloaded");
    let line = new.lines().count();
    assert_eq!(
        reloaded,
        [
            json!({"path": path, "revision": 2, "stage": "exact"}),
            json!({"path": path, "revision": 3, "stage": "exact", "line": line}),
        ]
    );
}

#[test]
fn a_reload_waits_for_the_job_and_then_the_new_text_is_parsed() {
    let (project, mut reader, path, opened) = held("big.csv", &csv());
    let new = format!("{}last,row,x,1,y\n", csv());
    project.file("big.csv", &new);
    reader.events("");
    assert_eq!(reader.call("doc.reload", json!({})), opened);
    has_the_new_text(&mut reader, &path, &opened, &new);
}

/// The watcher sees that the file is another than the one read, and what it
/// posts is a reload.
#[test]
fn a_change_on_the_disk_waits_for_the_job_and_then_the_new_text_is_parsed() {
    let (project, mut reader, path, opened) = held("big.csv", &csv());
    let new = format!("{}last,row,x,1,y\n", csv());
    // By a rename, so that no half written file is seen.
    project.file("new.tmp", &new);
    fs::rename(project.path("new.tmp"), &path).unwrap();
    let posted = reader
        .posted
        .recv_timeout(WATCHDOG)
        .expect("no change seen");
    assert_eq!(posted, path);
    reader.events("");
    let reloaded = reader.call("doc.reload", json!({ "path": posted }));
    assert_eq!(reloaded, opened);
    has_the_new_text(&mut reader, &path, &opened, &new);
}

/// A file that is gone for a moment, as when a program saves it by a
/// rename: the reload is an error and leaves the document as it was, which
/// is one that is being parsed.
#[test]
fn a_reload_of_a_file_that_is_gone_leaves_the_job_running() {
    let (_project, mut reader, path, opened) = held("big.csv", &csv());
    fs::remove_file(&path).unwrap();
    let refused = reader.ask("doc.reload", json!({}));
    let kind = refused.as_ref().map_err(Error::kind);
    assert_eq!(kind, Err("doc.not_found"));
    assert_eq!(reader.info(&path), opened);
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
}
