//! When the parsing of a large file that is read again fails or is
//! cancelled, the document that was open stays as it was, nothing is awaited
//! any more, and nothing is tried again before the next change or reload
//! (release 5, large-file-read-again).

mod large_again_common;

use std::sync::atomic::Ordering;

use large_again_common::*;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Cancel,
    Fail,
}

/// Ends `job`, the only one held, as `end` says; the next one is held again
/// and succeeds.
fn end_it(reader: &mut Reader, job: &str, end: End) {
    match end {
        End::Cancel => {
            reader.call("job.cancel", json!({ "job": job }));
            // Its worker ends all the same, too late.
            reader.gate.release(1);
        }
        End::Fail => {
            reader.gate.wait_arrived(1);
            reader.broken.store(true, Ordering::SeqCst);
            release_one(reader);
            reader.broken.store(false, Ordering::SeqCst);
        }
    }
}

#[track_caller]
fn the_old_document_stays(end: End) {
    let old = markdown();
    let (project, path, mut reader) = reading_again("big.md", &old);
    let before = (info(&mut reader, &path), reader.document());
    let new = format!("first\n\n{old}");
    project.file("big.md", &new);
    let job = reload_begins(&mut reader, &path, &before.0);
    end_it(&mut reader, &job, end);
    let state = match end {
        End::Cancel => "cancelled",
        End::Fail => "error",
    };
    for _ in 0..2 {
        // Nor is it a file that the parser failed on: it is the markdown it was.
        assert_eq!(info(&mut reader, &path), before.0);
        assert!(reader.document() == before.1);
        assert_eq!(reader.states(READ), [state], "tried again");
        // It is open: opening it reads nothing.
        assert_eq!(reader.open(&path), before.0);
        reader.turn_often();
    }
    assert_eq!(reader.events("doc.reloaded"), none());

    let next = reload_begins(&mut reader, &path, &before.0);
    assert_ne!(next, job);
    reader.release();
    assert_whole(&reader.info(&path), "markdown", 2);
    assert!(text(&reader) == new);
    let told = reader.events("doc.reloaded");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["line"], 1, "{told:?}");
    assert_eq!(reader.states(READ), [state, "done"]);
}

#[test]
fn after_a_failure_the_old_document_stays_and_the_next_reload_is_read() {
    the_old_document_stays(End::Fail);
}

#[test]
fn after_a_cancel_the_old_document_stays_and_the_next_reload_is_read() {
    the_old_document_stays(End::Cancel);
}

/// The text of a file whose first job failed is such a text until it is
/// parsed, while it is read again, too.
#[test]
fn a_file_whose_opening_failed_says_so_while_it_is_read_again() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let mut reader = Reader::held();
    let job = reader.open(&path)["job"].as_str().unwrap().to_owned();
    end_it(&mut reader, &job, End::Fail);
    let failed = info(&mut reader, &path);
    assert_eq!(failed["parse_failed"], json!(true), "the premise");
    reload_begins(&mut reader, &path, &failed);
    reader.release();
    let whole = info(&mut reader, &path);
    assert_whole(&whole, "table", 2);
    assert_eq!(whole.get("parse_failed"), None);
}

/// The error is that of any job whose worker panics.
#[test]
fn the_failed_job_has_its_error() {
    let (_project, path, mut reader) = reading_again("big.csv", &csv());
    let old = info(&mut reader, &path);
    let job = reload_begins(&mut reader, &path, &old);
    end_it(&mut reader, &job, End::Fail);
    let status = reader.call("job.status", json!({ "job": job }));
    assert_eq!(status["state"], "error", "{status}");
    assert_eq!(status["command"], READ, "{status}");
    assert!(status["error"]["message"].is_string(), "{status}");
}
