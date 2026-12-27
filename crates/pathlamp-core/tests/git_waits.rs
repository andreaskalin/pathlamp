//! A git that gets no further is ended, and the job says so
//! (git-waits-on-a-pipe): a file of the project's can be a named pipe that
//! nobody writes to, and git waits for ever when it opens it.
//!
//! * The questions before a call, which repository and what is configured
//!   there, end after `GitLimits::question`, whatever they do; every other
//!   call when git has got no time on the processor for `GitLimits::idle`,
//!   or while it has a child, for `GitLimits::helped`.
//! * The error is 1005, `git.timeout`. Its message says for how many
//!   seconds git was waited for, and that a file may be a pipe.
//! * No git is left then.

#![cfg(unix)]

mod git_support;
mod git_waits_session;
mod git_waits_support;

use std::path::Path;
use std::time::{Duration, Instant};

use git_waits_session::*;
use git_waits_support::{include_a_pipe, pipe};
use serde_json::json;

// A pipe in each of the three places, and in that of
// `.gitignore`.

#[test]
fn a_pipe_that_the_configuration_includes_ends_every_command() {
    assert_ends("inc", include_a_pipe, &ASKS, LIMITS.question);
}

#[test]
fn a_pipe_in_the_place_of_gitattributes_ends_every_command() {
    let put = |root: &Path| pipe(&root.join(".gitattributes"));
    assert_ends("att", put, &ASKS, LIMITS.idle);
}

#[test]
fn a_pipe_in_the_place_of_mailmap_ends_the_commands_that_read_it() {
    let put = |root: &Path| pipe(&root.join(".mailmap"));
    assert_ends("map", put, &["git.show", "git.blame"], LIMITS.idle);
}

#[test]
fn a_pipe_in_the_place_of_gitignore_ends_the_commands_that_read_it() {
    let put = |root: &Path| pipe(&root.join(".gitignore"));
    assert_ends("ign", put, &["git.status", "git.diff"], LIMITS.idle);
}

/// The questions take milliseconds: one that is busy for longer than the
/// limit, with a file that has no end for instance, is ended as well.
#[test]
fn a_question_that_is_busy_for_too_long_is_ended() {
    let mut session = session();
    for question in ["rev-parse", "config"] {
        let place = Place::new("bus");
        place.gits.act(question, "while :; do :; done");
        open(&mut session, &place.file());
        let error = git(&mut session, "git.status", json!({})).unwrap_err();
        assert_timed_out(&error, LIMITS.question);
        place.gits.assert_none_left(question);
    }
}

// What counts is the time on the processor that git itself has got.

#[test]
fn a_git_that_sleeps_is_ended() {
    let (place, shown) = show_with("exec sleep 60");
    assert_timed_out(&shown.unwrap_err(), LIMITS.idle);
    place.gits.assert_none_left("after a git that sleeps");
}

/// It is asked to end first; one that does not heed that is ended too.
#[test]
fn a_git_that_sleeps_and_does_not_heed_a_request_to_end_is_ended() {
    let (place, shown) = show_with("trap '' TERM; exec sleep 60");
    assert_timed_out(&shown.unwrap_err(), LIMITS.idle);
    place
        .gits
        .assert_none_left("after a git that does not heed");
}

/// The time without work counts from the last of it.
#[test]
fn a_git_that_stops_getting_on_is_ended() {
    let started = Instant::now();
    let (place, shown) = show_with(&slow("stops"));
    let error = shown.unwrap_err();
    assert_eq!((error.code(), error.kind()), (1005, "git.timeout"));
    at_least_slow(started, LIMITS.idle);
    place.gits.assert_none_left("after a git that stopped");
}

/// A git waits for its child, however long that takes; after the child
/// the time without work counts from its end. One that has ended counts as
/// ended also while git has not asked for its exit status.
#[test]
fn a_git_that_waits_without_end_after_its_child_is_ended() {
    for script in ["sleep 5; exec sleep 60", "sleep 5 & exec sleep 60"] {
        let started = Instant::now();
        let (place, shown) = show_with(script);
        let error = shown.unwrap_err();
        assert_eq!(
            (error.code(), error.kind()),
            (1005, "git.timeout"),
            "{script}"
        );
        let took = started.elapsed();
        let least = Duration::from_secs(5) + LIMITS.idle;
        assert!(took >= least, "{script}: ended too early, after {took:?}");
        place.gits.assert_none_left(script);
    }
}

/// Git keeps a filter of this kind running until it ends itself, as that
/// of Git LFS. The project says which files it is for, and so could have
/// git wait for its pipe with a child.
#[test]
fn a_git_that_waits_for_a_pipe_while_a_filter_stays_running_is_ended() {
    let mut session = session();
    let place = Place::new("sta");
    // It greets git as such a filter does, and offers nothing. Then it
    // neither reads nor ends when git is gone.
    let greeting = r"0016git-filter-server\n000eversion=2\n00000000";
    let script = format!("printf '{greeting}'; exec sleep 60");
    let filter = place.gits.program(place.repo.base(), "own-filter", &script);
    use_a_filter(&place, &format!("process = {}", filter.display()));
    pipe(&place.repo.root().join(".gitignore"));
    open(&mut session, &place.file());
    let job = start(&mut session, "git.status", json!({}));
    place.gits.wait_for("own-filter");
    let git = place.gits.wait_for("status");
    let error = end_of(&mut session, &job).unwrap_err();
    let error = error.unwrap_or_else(|| {
        let there = place.gits.there();
        panic!("not ended after {FOR_EVER:?}: {there:#?}, git {}", git.pid)
    });
    assert_timed_out(&error, LIMITS.helped);
    place.gits.assert_none_left("neither git nor the filter");
}
