//! A job that the reader started in the viewer and that fails says so on
//! the message line (failed-git-job-says-so), with the message of its
//! error, as a command that fails at once does. What says nothing is in
//! `failed_job_guard`.

#![cfg(unix)]

mod failed_job_common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../../pathlamp-core/tests/git_waits_support/mod.rs"]
mod git_waits_support;
mod no_watch;

use std::fs;
use std::time::Duration;

use failed_job_common::Viewer;
use git_waits_support::include_a_pipe;
use pathlamp_core::GitLimits;

/// `line`, typed at the prompt, starts a job of `command` that fails with
/// a message that has `reason` in it: that message is shown.
#[track_caller]
fn assert_says_why(viewer: &mut Viewer, line: &str, command: &str, reason: &str) {
    viewer.type_command(line);
    let message = viewer.failure_of(command);
    assert!(message.contains(reason), "{message:?}");
    viewer.assert_says(&message);
}

/// Leaves the files of the viewer in no repository.
fn without_repository() -> Viewer {
    let viewer = Viewer::new();
    fs::remove_dir_all(viewer.repo.root().join(".git")).unwrap();
    viewer
}

#[test]
fn a_git_status_that_fails_says_why() {
    let mut viewer = without_repository();
    let reason = "not a git repository";
    assert_says_why(&mut viewer, "git.status", "git.status", reason);
}

#[test]
fn a_git_diff_that_fails_says_why() {
    let mut viewer = without_repository();
    let reason = "not a git repository";
    assert_says_why(&mut viewer, "git.diff", "git.diff", reason);
}

#[test]
fn a_git_blame_that_fails_says_why() {
    let mut viewer = Viewer::new();
    let line = format!("git.blame path={}", viewer.repo.path("new.txt"));
    assert_says_why(&mut viewer, &line, "git.blame", "no such path");
}

#[test]
fn a_git_show_that_fails_says_why() {
    let mut viewer = Viewer::new();
    let line = "git.show id=nonesuch";
    assert_says_why(&mut viewer, line, "git.show", "unknown revision");
}

/// Its error has the code of a cancelled job, 1005, but the reader did not
/// cancel it.
#[test]
fn a_git_that_is_ended_since_it_got_no_further_says_so() {
    let mut viewer = Viewer::new();
    viewer.set_git_limits(GitLimits {
        question: Duration::from_secs(1),
        ..GitLimits::default()
    });
    include_a_pipe(&viewer.repo.root());
    let reason = "waited 1 s for git";
    assert_says_why(&mut viewer, "git.status", "git.status", reason);
}

#[test]
fn a_job_that_a_key_started_says_why_it_failed() {
    let mut viewer = Viewer::with_config("[keys.document]\nf5 = \"git.show id=nonesuch\"\n");
    viewer.key("f5");
    let message = viewer.failure_of("git.show");
    viewer.assert_says(&message);
}

/// The rule is not one of git's.
#[test]
fn a_job_of_another_kind_says_why_it_failed() {
    let mut viewer = Viewer::new();
    let gate = viewer.gate("gate");
    viewer.type_command(&format!("test.fails gate={gate} says=broken"));
    viewer.assert_does_not_say("broken");
    fs::write(gate, "").unwrap();
    viewer.failure_of("test.fails");
    viewer.assert_says("broken");
}

#[test]
fn a_job_that_fails_when_another_document_is_shown_says_why() {
    let mut viewer = Viewer::new();
    let gate = viewer.gate("gate");
    viewer.type_command(&format!("test.fails gate={gate} says=broken"));
    let other = viewer.repo.path("new.txt");
    viewer.type_command(&format!("doc.open path={other}"));
    viewer.assert_says("new.txt");
    fs::write(gate, "").unwrap();
    viewer.failure_of("test.fails");
    viewer.assert_says("broken");
}

/// As any message: until the reader's next key, and not again.
#[test]
fn the_message_stays_until_the_next_key_and_is_seen_once() {
    let mut viewer = Viewer::new();
    viewer.type_command("git.show id=nonesuch");
    let message = viewer.failure_of("git.show");
    viewer.request("doc.info", serde_json::json!({}));
    viewer.assert_says(&message);
    viewer.key("j");
    viewer.assert_does_not_say(&message);
    viewer.key("k");
    viewer.assert_does_not_say(&message);
}

/// Each of two jobs that run at the same time has its own message.
#[test]
fn two_jobs_that_fail_one_after_the_other_both_say_why() {
    let mut viewer = Viewer::new();
    let gates = ["first", "second"].map(|name| (name, viewer.gate(name)));
    for (name, gate) in &gates {
        viewer.type_command(&format!("test.fails gate={gate} says={name}-broken"));
    }
    for (name, gate) in &gates {
        fs::write(gate, "").unwrap();
        viewer.failure_of("test.fails");
        viewer.assert_says(&format!("{name}-broken"));
    }
}
