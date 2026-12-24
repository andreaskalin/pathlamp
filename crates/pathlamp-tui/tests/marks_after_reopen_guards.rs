//! Guards of marks-after-reopen: what is right today and has to stay so.
//! A file closed and opened again unchanged, and a `git.marks` job begun
//! for a text before the file was closed, which ends after the job of
//! the text opened again.

#![cfg(unix)]

mod marks_reopen_common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use marks_reopen_common::*;
use serde_json::json;

#[test]
fn as_opened_unchanged_doc_open_in_several_requests() {
    reopened(false, false, Way::Open, Requests::Several);
}

#[test]
fn as_opened_unchanged_doc_open_in_one_request() {
    reopened(false, false, Way::Open, Requests::One);
}

#[test]
fn as_opened_unchanged_doc_open_behind_the_pane_in_several_requests() {
    reopened(false, false, Way::PaneOpen, Requests::Several);
}

#[test]
fn as_opened_unchanged_doc_open_behind_the_pane_in_one_request() {
    reopened(false, false, Way::PaneOpen, Requests::One);
}

#[test]
fn as_opened_unchanged_pane_close_in_several_requests() {
    reopened(false, false, Way::PaneClose, Requests::Several);
}

#[test]
fn as_opened_unchanged_pane_close_in_one_request() {
    reopened(false, false, Way::PaneClose, Requests::One);
}

#[test]
fn as_opened_unchanged_nav_back_in_several_requests() {
    reopened(false, false, Way::Back, Requests::Several);
}

#[test]
fn as_opened_unchanged_nav_back_in_one_request() {
    reopened(false, false, Way::Back, Requests::One);
}

#[test]
fn a_job_of_the_text_before_the_close_that_ends_last_does_not_win() {
    let mut f = marked();
    let file = f.file.clone();
    // The first job from here on waits until the test lets it end; the
    // ones after it pass.
    let old = Gate::default();
    old.close();
    let (ended, has_ended) = mpsc::channel::<()>();
    let jobs = Arc::new(AtomicUsize::new(0));
    let hold = old.hook();
    let ended = Arc::new(Mutex::new(ended));
    f.view.session_mut().hold_git_marks(move || {
        if jobs.fetch_add(1, Ordering::SeqCst) == 0 {
            hold();
            let _ = ended.lock().unwrap().send(());
        }
    });
    f.repo.write("f.txt", RELOADED.as_bytes());
    f.ok("doc.reload", json!({ "path": file }));
    old.wait_arrived(1);
    f.ok("doc.close", json!({ "path": file }));
    f.repo.write("f.txt", AFTER.as_bytes());
    f.ok("doc.open", json!({ "path": file }));
    settle(&mut f.view, "git.marks");
    assert_eq!(f.marks(), ["~ DELTA"]);
    old.open();
    has_ended.recv().unwrap();
    // Some turns, in which what the old job sent is taken.
    for _ in 0..20 {
        assert_eq!(f.marks(), ["~ DELTA"]);
    }
}
