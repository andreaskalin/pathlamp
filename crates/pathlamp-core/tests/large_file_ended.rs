//! A job that is cancelled or fails leaves the large file the text it is:
//! nothing is awaited any more and nothing is tried again by itself, but a
//! new opening and a reload do (release 5, large-file-parsed-beside-the-loop).

mod large_file_common;

use std::sync::atomic::Ordering;

use large_file_common::*;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Cancel,
    Fail,
}

/// `big.csv` opened and its job ended as `end` says; the next one is let
/// through and succeeds.
fn ended(end: End) -> (Project, Reader, String) {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    reader.broken.store(end == End::Fail, Ordering::SeqCst);
    let opened = reader.open(&path);
    match end {
        End::Cancel => {
            if let Some(job) = opened["job"].as_str() {
                reader.call("job.cancel", json!({ "job": job }));
            }
            // It ends all the same, too late.
            reader.gate.open();
        }
        End::Fail => reader.release(),
    }
    reader.broken.store(false, Ordering::SeqCst);
    (project, reader, path)
}

#[track_caller]
fn stays_text(end: End) {
    let (_project, mut reader, path) = ended(end);
    let state = match end {
        End::Cancel => "cancelled",
        End::Fail => "error",
    };
    for _ in 0..2 {
        assert_whole(&reader.info(&path), "text", 1);
        let list = reader.call("doc.list", json!({}));
        assert_whole(&list["documents"][0], "text", 1);
        assert_eq!(reader.states(READ), [state], "one job, and it has ended");
        reader.turn_often();
        // It is open: the document it has is kept.
        assert_whole(&reader.open(&path), "text", 1);
        let there = json!({"path": path, "line": 50});
        reader.call("nav.goto", there);
    }
    assert_eq!(reader.events("doc.reloaded"), [json!(null); 0]);
}

#[test]
fn after_a_cancel_the_file_stays_text_and_no_job_is_started_by_itself() {
    stays_text(End::Cancel);
}

#[test]
fn after_a_failure_the_file_stays_text_and_no_job_is_started_by_itself() {
    stays_text(End::Fail);
}

#[track_caller]
fn tried_again_when_opened_anew(end: End) {
    let (_project, mut reader, path) = ended(end);
    let first = reader.jobs(READ);
    reader.gate = Default::default();
    reader.call("doc.close", json!({ "path": path }));
    let opened = reader.open(&path);
    assert_eq!(opened["revision"], 1, "{opened}");
    let job = opened["job"].as_str().expect("the id of a new job");
    assert!(!first.iter().any(|(id, _)| id == job), "{first:?}: {job}");
    reader.settle(READ);
    assert_whole(&reader.info(&path), "table", 2);
}

#[test]
fn after_a_cancel_a_new_opening_tries_again() {
    tried_again_when_opened_anew(End::Cancel);
}

#[test]
fn after_a_failure_a_new_opening_tries_again() {
    tried_again_when_opened_anew(End::Fail);
}

#[track_caller]
fn parsed_by_a_reload(end: End) {
    let (_project, mut reader, path) = ended(end);
    assert_whole(&reader.info(&path), "text", 1);
    let reloaded = reader.call("doc.reload", json!({}));
    assert_whole(&reloaded, "table", 2);
    reader.turn_often();
    assert_whole(&reader.info(&path), "table", 2);
    assert_eq!(reader.states(READ).len(), 1, "a reload parses at once");
}

#[test]
fn after_a_cancel_a_reload_parses_the_file() {
    parsed_by_a_reload(End::Cancel);
}

#[test]
fn after_a_failure_a_reload_parses_the_file() {
    parsed_by_a_reload(End::Fail);
}

/// The error is that of any job whose worker panics.
#[test]
fn the_failed_job_has_its_error() {
    let (_project, mut reader, _path) = ended(End::Fail);
    let finished = reader.events("job.finished");
    let of_it: Vec<_> = finished.iter().filter(|e| e["command"] == READ).collect();
    assert_eq!(of_it.len(), 1, "{finished:?}");
    assert_eq!(of_it[0]["state"], "error", "{of_it:?}");
    assert!(of_it[0]["error"]["message"].is_string(), "{of_it:?}");
}
