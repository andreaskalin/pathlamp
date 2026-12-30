//! A file that cannot be read when the reload that was remembered for it is
//! made (release 5, large-file-read-again): the job's result has the document
//! that was parsed, and beside it the error of the read, in `unread`.

mod large_again_common;

use std::fs;

use large_again_common::*;
use pathlamp_core::command::Error;
use serde_json::{Value, json};

/// Whether the result of the only job says of the file at `path`, whose
/// document is at `revision`, what `doc.reload` says of it now.
#[track_caller]
fn says_why(reader: &mut Reader, path: &str, revision: u64) {
    let (job, state) = reader.jobs(READ).remove(0);
    assert_eq!(state, "done");
    let mut result = reader.call("job.status", json!({ "job": job }))["result"].take();
    let unread = result.as_object_mut().unwrap().remove("unread");
    let error: Error = reader
        .ask("doc.reload", json!({ "path": path }))
        .expect_err("the file is not there");
    assert_eq!(unread, Some(json!(error)), "{result}");
    assert_whole(&result, "table", revision);
    let now = info(reader, path);
    assert_eq!(now.get("unread"), None, "{now}");
    for key in ["path", "revision", "blocks"] {
        assert_eq!(result[key], now[key], "{key}");
    }
}

/// Reloads the file at `path`, which a job reads.
fn remember(reader: &mut Reader, path: &str) {
    let answer: Value = reader.call("doc.reload", json!({ "path": path }));
    assert!(answer["job"].is_string(), "{answer}");
}

#[test]
fn the_error_of_the_remembered_reload_is_beside_the_document() {
    let (_project, path, mut reader) = reading_again("big.csv", &csv());
    remember(&mut reader, &path);
    remember(&mut reader, &path);
    fs::remove_file(&path).unwrap();
    release_one(&mut reader);
    says_why(&mut reader, &path, 2);
}

#[test]
fn after_an_opening_too() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    assert_reading(&reader.open(&path));
    remember(&mut reader, &path);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    release_one(&mut reader);
    says_why(&mut reader, &path, 2);
}
