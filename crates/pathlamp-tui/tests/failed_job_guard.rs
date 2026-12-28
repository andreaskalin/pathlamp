//! What stays as it is when a failed job of the reader's says why
//! (failed-git-job-says-so): a job that nobody asked for, one that was
//! cancelled and one of another client's say nothing, and a job that tells
//! of its failure in its own words goes on to do so.

#![cfg(unix)]

mod failed_job_common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
mod no_watch;

use std::fs;

use failed_job_common::Viewer;
use serde_json::json;

/// The marks are asked for when the reader opens a file of a repository
/// that git was asked about, here one that git cannot read any more.
#[test]
fn guard_the_change_marks_that_fail_say_nothing() {
    let mut viewer = Viewer::new();
    viewer.type_command("git.status");
    assert_eq!(viewer.end_of("git.status")["state"], "done");
    // The marks of `f.txt` are done with git before git is broken.
    assert_eq!(viewer.end_of("git.marks")["state"], "done");
    fs::write(viewer.repo.root().join(".git/config"), "[broken\n").unwrap();
    let new = viewer.repo.path("new.txt");
    viewer.type_command(&format!("doc.open path={new}"));
    let message = viewer.failure_of("git.marks");
    assert!(message.contains("config"), "{message:?}");
    viewer.assert_does_not_say(&message);
}

#[test]
fn guard_a_cancelled_job_says_nothing() {
    let mut viewer = Viewer::new();
    let gate = viewer.gate("gate");
    viewer.type_command(&format!("test.fails gate={gate} says=broken"));
    let before = viewer.message_line();
    let jobs = viewer.request("job.list", json!({}));
    let jobs = jobs["jobs"].as_array().unwrap();
    let job = jobs.iter().find(|job| job["command"] == "test.fails");
    let job = job.expect("the job runs")["job"].clone();
    viewer.request("job.cancel", json!({ "job": job }));
    assert_eq!(viewer.end_of("test.fails")["state"], "cancelled");
    assert_eq!(viewer.message_line(), before);
}

#[test]
fn guard_a_failed_job_of_another_client_says_nothing() {
    let mut viewer = Viewer::new();
    let before = viewer.message_line();
    viewer.request("git.show", json!({"id": "nonesuch"}));
    viewer.failure_of("git.show");
    assert_eq!(viewer.message_line(), before);
}

/// The error's own message is a longer one.
#[test]
fn guard_a_user_command_that_times_out_says_so_in_its_own_words() {
    let config = "[commands.x]\nrun = \"/bin/sleep 30\"\ntimeout = \"100ms\"\n\
                  [keys.document]\nf5 = \"user.x\"\n";
    let mut viewer = Viewer::with_config(config);
    viewer.key("f5");
    let message = viewer.failure_of("user.x");
    viewer.assert_says("user.x: timed out");
    viewer.assert_does_not_say(&message);
}
