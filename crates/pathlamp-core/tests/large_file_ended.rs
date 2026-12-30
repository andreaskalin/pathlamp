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
    reader.call("doc.reload", json!({}));
    reader.settle(READ);
    assert_whole(&reader.info(&path), "table", 2);
    reader.turn_often();
    assert_whole(&reader.info(&path), "table", 2);
    let states = reader.states(READ);
    assert_eq!(states[1..], ["done"], "one more job, by the reload");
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

/// A client that comes later is told that the text is not what the file was
/// opened for, for as long as it is open, however many jobs have ended
/// since.
#[test]
fn a_file_whose_job_failed_says_so_until_it_is_parsed() {
    let (project, mut reader, path) = ended(End::Fail);
    let failed = json!(true);
    assert_eq!(reader.info(&path)["parse_failed"], failed);
    assert_eq!(reader.open(&path)["parse_failed"], failed);
    let list = reader.call("doc.list", json!({}));
    assert_eq!(list["documents"][0]["parse_failed"], failed, "{list}");
    let session = reader.call("session.info", json!({}));
    assert_eq!(session["documents"][0]["parse_failed"], failed);

    let small = project.dir.join("small");
    std::fs::create_dir(&small).unwrap();
    for _ in 0..=pathlamp_core::jobs::KEPT_NEWER {
        let search = json!({"pattern": "none", "path": small});
        let started = reader.call("search.tree", search);
        let job = started["job"].as_str().unwrap();
        reader.session.wait_job(job, Some(WATCHDOG)).unwrap();
    }
    assert_eq!(reader.jobs(READ), [], "the job is forgotten");
    assert_eq!(reader.info(&path)["parse_failed"], failed);

    reader.call("doc.reload", json!({ "path": path }));
    reader.settle(READ);
    assert_whole(&reader.info(&path), "table", 2);
    assert_eq!(reader.info(&path).get("parse_failed"), None);
}

/// Nothing is wrong with a file whose job was cancelled.
#[test]
fn a_file_whose_job_was_cancelled_has_not_failed() {
    let (_project, mut reader, path) = ended(End::Cancel);
    reader.turn_often();
    assert_eq!(reader.info(&path).get("parse_failed"), None);
}
