//! A formatting job that is cancelled or fails takes `formatting…` off
//! the status line (P128, the first criterion of the story).

mod formatting_word_common;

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
