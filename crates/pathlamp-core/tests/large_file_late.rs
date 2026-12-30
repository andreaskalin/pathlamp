//! What a reader does after the worker that parses a large file has ended,
//! and before the loop has taken in what it made (release 5,
//! large-file-parsed-beside-the-loop): the late document changes nothing
//! that was closed, read again or given up.

mod large_file_common;

use std::fs;
use std::sync::mpsc;

use large_file_common::*;
use serde_json::json;

/// A large file whose worker has ended, with nothing taken in yet, and its
/// job.
fn made(name: &str, text: &str) -> (Project, Reader, String, String) {
    let project = Project::new();
    let path = project.file(name, text);
    let mut reader = Reader::held();
    let (wake, woken) = mpsc::channel();
    reader.session.set_job_waker(move || {
        let _ = wake.send(());
    });
    let opened = reader.open(&path);
    assert_reading(&opened);
    let job = opened["job"].as_str().unwrap().to_owned();
    // This worker alone: the next one waits.
    reader.gate.wait_arrived(1);
    reader.gate.release(1);
    woken.recv_timeout(WATCHDOG).expect("the worker ends");
    (project, reader, path, job)
}

#[test]
fn closed_the_file_does_not_come_back() {
    let (_project, mut reader, path, _) = made("big.csv", &csv());
    reader.call("doc.close", json!({ "path": path }));
    reader.events("");
    reader.turn_often();
    let error = reader.ask("doc.info", json!({ "path": path })).unwrap_err();
    assert_eq!(error.kind(), "doc.not_open");
    assert!(reader.events("doc.reloaded").is_empty());
}

#[test]
fn closed_and_opened_again_it_is_what_the_new_opening_reads() {
    let (project, mut reader, path, _) = made("big.csv", &csv());
    reader.call("doc.close", json!({ "path": path }));
    project.file("big.csv", &format!("new,row\n{}", csv()));
    assert_reading(&reader.open(&path));
    reader.turn_often();
    assert_reading(&reader.info(&path));
    reader.release();
    assert_whole(&reader.info(&path), "table", 2);
    assert!(reader.document().text.text().starts_with("new,row\n"));
}

#[test]
fn read_again_it_has_the_new_text() {
    let (_project, mut reader, path, _) = made("big.csv", &csv());
    fs::write(&path, format!("new,row\n{}", csv())).unwrap();
    reader.call("doc.reload", json!({ "path": path }));
    reader.release();
    reader.turn_often();
    // What the worker had made is taken in first.
    assert_whole(&reader.info(&path), "table", 3);
    assert!(reader.document().text.text().starts_with("new,row\n"));
}

#[test]
fn cancelled_it_is_the_text_or_the_parsed_document_and_stays_so() {
    let (_project, mut reader, path, job) = made("big.csv", &csv());
    // Too late to cancel once the job's end was taken in.
    let cancelled = reader.ask("job.cancel", json!({ "job": job })).is_ok()
        && reader.states(READ) == ["cancelled"];
    let (kind, revision) = if cancelled { ("text", 1) } else { ("table", 2) };
    assert_whole(&reader.info(&path), kind, revision);
    reader.turn_often();
    assert_whole(&reader.info(&path), kind, revision);
}
