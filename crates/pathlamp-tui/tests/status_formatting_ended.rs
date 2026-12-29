//! A formatting job that is cancelled or fails takes `formatting…` off
//! the status line, and no other is started by itself (P128).

mod formatting_word_common;

use std::sync::atomic::Ordering;

use formatting_word_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

#[track_caller]
fn no_longer_says_it(view: &mut EventLoop) {
    // A second screen: nothing brings the word back.
    for _ in 0..2 {
        let row = status(view);
        assert!(!row.contains("formatting"), "{row:?}");
    }
}

fn formatting_job(view: &mut EventLoop) -> Value {
    let jobs = ok(view, "job.list", json!({}));
    jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|job| job["command"] == "doc.format")
        .expect("a formatting job")["job"]
        .clone()
}

#[test]
fn a_cancelled_job_takes_the_word_away() {
    let (_tmp, path) = project("big.json", &large_json());
    let (mut view, gate) = held(&path, WIDE, Glyphs::Unicode, true);
    assert!(status(&mut view).contains("formatting…"));
    let job = formatting_job(&mut view);
    ok(&mut view, "job.cancel", json!({"job": job}));
    no_longer_says_it(&mut view);
    gate.open();
}

#[test]
fn a_failed_job_takes_the_word_away() {
    let (_tmp, path) = project("big.json", &large_json());
    let fail = Gate::default();
    fail.close();
    let (mut view, gate) = failing(&path, fail.clone());
    assert!(status(&mut view).contains("formatting…"));
    let job = formatting_job(&mut view);
    fail.open();
    let started = std::time::Instant::now();
    while ok(&mut view, "job.status", json!({"job": job}))["state"] == "running" {
        assert!(started.elapsed().as_secs() < 60, "the job never failed");
        std::thread::yield_now();
    }
    no_longer_says_it(&mut view);
    gate.open();
}

/// The rows are not awaited, the text is as written and the one job is
/// the only one there has been.
#[track_caller]
fn waits_no_more(view: &mut EventLoop, case: &str) {
    turn_often(view);
    let jobs = formatting_jobs(view);
    assert_eq!(jobs.len(), 1, "{case}: {jobs:?}");
    let format = ok(view, "view.info", json!({}))["format"].clone();
    assert_eq!(format["formatted"], json!(false), "{case}: {format}");
    assert_ne!(format["reason"], json!("pending"), "{case}: {format}");
    let screen = rows(view);
    assert!(
        screen
            .iter()
            .any(|row| row.contains("[{\"id\":0,\"label\":\"item 0\"}")),
        "{case}: {screen:#?}"
    );
    no_longer_says_it(view);
}

#[test]
fn after_a_cancel_no_other_job_is_started_however_often_the_loop_turns() {
    let (_tmp, path) = project("big.json", &large_json());
    for auto in [true, false] {
        let mut view = ended(&path, auto, End::Cancel);
        waits_no_more(&mut view, &format!("auto {auto}"));
    }
}

#[test]
fn a_job_that_fails_every_time_is_started_once() {
    let (_tmp, path) = project("big.json", &large_json());
    for auto in [true, false] {
        let workers = Workers::default();
        workers.broken.store(true, Ordering::SeqCst);
        workers.fail.close();
        let mut view = working(&path, &workers, auto);
        if !auto {
            key(&mut view, "=");
        }
        let job = formatting_jobs(&mut view).remove(0);
        workers.fail.open();
        until_ended(&mut view, &job);
        waits_no_more(&mut view, &format!("auto {auto}"));
    }
}
