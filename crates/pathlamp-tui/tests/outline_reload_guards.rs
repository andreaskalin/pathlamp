//! A viewer without colour, its outline pane open, whose source file is
//! reloaded while the job for the outline runs: the pane lists the
//! definitions of the new text with no further command (release 5,
//! outline-after-a-reload-while-parsed). It does so today too: the job of
//! the text before ends with `sym.upgraded`, and the pane asks again.

mod job_gate_common;

use std::time::{Duration, Instant};

use job_gate_common::*;
use pathlamp_term::ColorDepth;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// Turns the loop until no job runs and none was started in the last turn.
fn settle_all(view: &mut EventLoop) {
    let give_up = Instant::now() + Duration::from_secs(60);
    let mut quiet = 0;
    while quiet < 2 {
        let jobs = ok(view, "job.list", json!({}));
        let running = |job: &Value| job["state"] == "running";
        quiet = match jobs["jobs"].as_array().unwrap().iter().any(running) {
            true => 0,
            false => quiet + 1,
        };
        assert!(Instant::now() < give_up, "a job never ended: {jobs}");
        std::thread::yield_now();
    }
}

/// The names in the outline pane, one for each row that has one.
fn pane(view: &mut EventLoop) -> Vec<String> {
    let rows = rows(view);
    rows[2..rows.len() - 1]
        .iter()
        .filter_map(|row| row.split_once('│'))
        // The selected entry has a mark before it.
        .map(|(pane, _)| pane.trim_start_matches(['>', ' ']).trim_end().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The file reloaded with each of `texts` while the job for the first text
/// is held; what the pane lists when the jobs have ended.
fn listed_after(texts: &[&str]) -> Vec<String> {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-outline-reload-")
        .tempdir()
        .unwrap();
    let path = tmp.path().canonicalize().unwrap().join("code.rs");
    std::fs::write(&path, "fn old_one() {}\n").unwrap();
    let gate = Gate::default();
    gate.close();
    let mut session = session();
    session.hold_highlighting(gate.hook());
    let mut view = viewing(session, path.to_str().unwrap(), ColorDepth::None);
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    gate.wait_arrived(1);
    for text in texts {
        std::fs::write(&path, text).unwrap();
        ok(&mut view, "doc.reload", json!({}));
    }
    gate.open();
    settle_all(&mut view);
    pane(&mut view)
}

const NEW: &str = "fn new_one() {}\n\nfn new_two() {}\n";

#[test]
fn the_pane_lists_the_definitions_of_the_new_text_after_a_reload() {
    assert_eq!(listed_after(&[NEW]), ["new_one", "new_two"]);
}

#[test]
fn the_pane_lists_the_definitions_of_the_last_text_after_three_reloads() {
    let texts = [NEW, "fn old_one() {}\n", "// Last.\nfn last_one() {}\n"];
    assert_eq!(listed_after(&texts), ["last_one"]);
}
