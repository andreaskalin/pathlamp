//! A program that git started and left behind with its output open does not
//! hold the job (git-child-keeps-the-output). Once git has ended, its
//! output is read for two seconds more and then taken as it is, and what is
//! left of its group is ended; a cancel in that time ends the job at once.
//!
//! The program is the reader's own helper, which sleeps for a minute.

#![cfg(unix)]

mod git_support;
mod git_waits_session;
mod git_waits_support;

use std::time::{Duration, Instant};

use git_waits_session::*;
use git_waits_support::SOON;
use serde_json::{Value, json};

/// When a job counts as held by the helper: long after the two seconds, on
/// a busy machine too, and long before the helper ends.
const HELD: Duration = Duration::from_secs(15);

/// Has the git of `git.show` start the helper, with `redirected` output,
/// and go on with `then`; without `exit` in it, as the real git.
fn leave_a_helper(place: &Place, redirected: &str, then: &str) {
    // It does not heed a request to end.
    let script = "trap '' TERM; exec sleep 60";
    let helper = place.gits.program(place.repo.base(), "helper", script);
    let script = format!("'{}' {redirected} &\n{then}", helper.display());
    place.gits.act("show", &script);
}

/// Asks `git.show` and waits for the end of its job, which must come before
/// the helper's.
#[track_caller]
fn show(place: &Place) -> Result<Value, pathlamp_core::command::Error> {
    let mut session = session();
    open(&mut session, &place.file());
    let job = start(&mut session, "git.show", json!({"id": "HEAD"}));
    let shown = session.wait_job(&job, Some(HELD));
    if let Err(error) = &shown {
        assert_ne!(error.kind(), "job.timeout", "still held after {HELD:?}");
        return shown;
    }
    let document = session.current_document().expect("the commit is open");
    let text = document.text.text();
    assert!(text.contains("+one\n+two\n+three\n"), "{text}");
    shown
}

#[test]
fn a_helper_that_keeps_the_output_open_does_not_hold_the_answer() {
    let place = Place::new("out");
    leave_a_helper(&place, "2>/dev/null", "");
    show(&place).unwrap();
    place.gits.assert_none_left("after the answer");
}

#[test]
fn a_helper_that_keeps_the_error_output_open_does_not_hold_the_error() {
    let place = Place::new("err");
    let fails = "echo 'fatal: no more' >&2; exit 3";
    leave_a_helper(&place, ">/dev/null", fails);
    let error = show(&place).unwrap_err();
    assert_eq!(
        error.message(),
        "git ended with exit status 3: fatal: no more"
    );
    place.gits.assert_none_left("after the error");
}

/// `job.cancel` answers at once whatever the worker does: that it ends is
/// seen by the helper. Of some tries the fastest counts, since a busy
/// machine can make each longer; without the cancel all take two seconds.
#[test]
fn a_cancel_after_git_has_ended_ends_the_helper_at_once() {
    const AT_ONCE: Duration = Duration::from_secs(1);
    let mut session = session();
    let mut took = Vec::new();
    for _ in 0..3 {
        let place = Place::new("can");
        leave_a_helper(&place, "", "");
        open(&mut session, &place.file());
        let job = start(&mut session, "git.show", json!({"id": "HEAD"}));
        place.gits.wait_for("helper");
        let give_up = Instant::now() + SOON;
        while place.gits.there().iter().any(|git| git.call != "helper") {
            assert!(Instant::now() < give_up, "git has not ended");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Time for the worker to see that git has ended.
        std::thread::sleep(Duration::from_millis(200));
        let cancelled = Instant::now();
        call(&mut session, "job.cancel", json!({ "job": job }));
        place.gits.assert_none_left("after the cancel");
        took.push(cancelled.elapsed());
        if took.last() < Some(&AT_ONCE) {
            return;
        }
    }
    panic!("ended only after {took:?}");
}
