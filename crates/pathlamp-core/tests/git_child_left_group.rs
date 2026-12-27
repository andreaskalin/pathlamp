//! A program that git started, that has left git's process group and has
//! the output open still, cannot be ended with the group: the job goes on
//! without it (git-child-keeps-the-output).

#![cfg(unix)]

mod git_support;
mod git_waits_session;
mod git_waits_support;

use std::time::{Duration, Instant};

use git_waits_session::*;
use serde_json::json;

#[test]
fn a_helper_that_has_left_the_group_does_not_hold_the_answer_and_goes_on() {
    let mut session = session();
    let place = Place::new("set");
    // The process stays the one that is written down, and `Gits` ends it
    // when the test is over, also when it fails.
    let has_left = place.repo.base().join("has-left").display().to_string();
    let script = format!(
        "exec perl -e 'use POSIX; POSIX::setsid() > 0 or die; \
         open(my $left, \">\", \"{has_left}\"); exec \"sleep\", \"60\"'"
    );
    let helper = place.gits.program(place.repo.base(), "helper", &script);
    let wait = format!("while [ ! -e '{has_left}' ]; do sleep 0.01; done");
    let start = format!("'{}' & echo early; {wait}; exit 0", helper.display());
    place.gits.act("show", &start);
    open(&mut session, &place.file());
    let started = Instant::now();
    git(&mut session, "git.show", json!({"id": "HEAD"})).unwrap();
    assert!(started.elapsed() < Duration::from_secs(15));
    let document = session.current_document().expect("the output is open");
    assert_eq!(document.text.text(), "early\n");
    let left = place.gits.there();
    assert_eq!(left.len(), 1, "{left:#?}");
    assert_eq!(left[0].call, "helper");
}
