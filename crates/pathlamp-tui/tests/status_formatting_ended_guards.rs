//! Around a formatting job that ends: what is said of a failure, and
//! the job that follows one cancelled for another `format.max_line`.

mod formatting_word_common;

use std::sync::atomic::Ordering;

use formatting_word_common::*;
use pathlamp_layout::Glyphs;
use serde_json::json;

const PANICKED: &str = "the job's worker panicked";

#[test]
fn another_max_line_while_a_job_runs_cancels_it_for_a_new_one() {
    let (_tmp, path) = project("big.json", &large_json());
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, true);
    let old = formatting_jobs(&mut view).remove(0);
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.max_line", "value": 2_097_152}),
    );
    turn_often(&mut view);
    let jobs = formatting_jobs(&mut view);
    assert_eq!(jobs.len(), 2, "{jobs:?}");
    let status = ok(&mut view, "job.status", json!({"job": old}));
    assert_eq!(status["state"], json!("cancelled"), "{status}");
    release(&mut view, &gate);
    let format = ok(&mut view, "view.info", json!({}))["format"].clone();
    assert_eq!(format["formatted"], json!(true), "{format}");
}

#[test]
fn a_failure_after_the_key_is_said_on_the_message_line() {
    let (_tmp, path) = project("big.json", &large_json());
    let workers = Workers::default();
    workers.broken.store(true, Ordering::SeqCst);
    workers.fail.close();
    let mut view = working(&path, &workers, false);
    key(&mut view, "=");
    let job = formatting_jobs(&mut view).remove(0);
    workers.fail.open();
    until_ended(&mut view, &job);
    let row = status(&mut view);
    assert!(row.contains(PANICKED), "{row:?}");
}

#[test]
fn a_failure_after_format_auto_says_nothing() {
    let (_tmp, path) = project("big.json", &large_json());
    let workers = Workers::default();
    workers.broken.store(true, Ordering::SeqCst);
    workers.fail.close();
    let mut view = working(&path, &workers, true);
    let job = formatting_jobs(&mut view).remove(0);
    workers.fail.open();
    until_ended(&mut view, &job);
    let row = status(&mut view);
    assert!(!row.contains(PANICKED), "{row:?}");
}
