//! What stays as it is when a program that git left behind no longer holds
//! the job (git-child-keeps-the-output): what comes soon after git's end is
//! read, and an ordinary git is not waited for. That a large output is read
//! whole is in `git_waits_guard`, and what a user command leaves behind in
//! `user_commands`.

#![cfg(unix)]

mod git_support;
mod git_waits_session;
mod git_waits_support;

use std::time::{Duration, Instant};

use git_waits_session::*;
use serde_json::json;

#[test]
fn guard_what_a_child_writes_soon_after_the_end_of_git_is_read() {
    let mut session = session();
    let place = Place::new("lat");
    let script = "echo early; (sleep 0.3; echo late) & exit 0";
    place.gits.act("show", script);
    open(&mut session, &place.file());
    git(&mut session, "git.show", json!({"id": "HEAD"})).unwrap();
    let document = session.current_document().expect("the output is open");
    assert_eq!(document.text.text(), "early\nlate\n");
}

/// The fastest of some counts, since a busy machine can make each longer.
#[test]
fn guard_an_ordinary_git_is_not_waited_for_after_its_end() {
    let mut session = session();
    let place = Place::new("ord");
    open(&mut session, &place.file());
    let took = (0..5).map(|_| {
        let started = Instant::now();
        git(&mut session, "git.show", json!({"id": "HEAD"})).unwrap();
        started.elapsed()
    });
    let fastest = took.min().unwrap();
    assert!(fastest < Duration::from_secs(1), "{fastest:?}");
}
