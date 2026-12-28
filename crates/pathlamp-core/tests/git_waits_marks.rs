//! The change marks (`git.marks`) and a git that gets no further
//! (git-waits-on-a-pipe): their job ends with the error of the other
//! commands, and they do not ask about that work tree again until a git
//! command of the reader's has succeeded there.

#![cfg(unix)]

mod git_support;
mod git_waits_session;
mod git_waits_support;

use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

use git_waits_session::*;
use git_waits_support::{include_a_pipe, pipe};
use pathlamp_core::Session;
use pathlamp_core::command::Error;
use serde_json::{Value, json};

/// The `git.marks` jobs so far, oldest first.
fn marks_jobs(session: &mut Session) -> Vec<String> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "git.marks")
        .map(|job| job["job"].as_str().unwrap().to_owned())
        .collect()
}

/// The end of the newest `git.marks` job, one that `before` does not have.
#[track_caller]
fn new_marks(session: &mut Session, before: &[String]) -> Result<Value, Error> {
    let jobs = marks_jobs(session);
    let newest = jobs.last().filter(|job| !before.contains(job));
    let newest = newest.unwrap_or_else(|| panic!("no new job of the change marks: {jobs:?}"));
    end_of(session, newest).map_err(|error| {
        error.unwrap_or_else(|| panic!("the change marks: not ended after {FOR_EVER:?}"))
    })
}

/// The change marks run into the pipe that `put` puts there, are ended
/// after `limit`, and come back, once `take_away` has taken it away, with
/// the reader's next command and not before.
#[track_caller]
fn assert_marks_rest(name: &str, put: impl Fn(&Path), take_away: impl Fn(&Path), limit: Duration) {
    let mut session = session_with(LIMITS);
    let place = Place::new(name);
    let root = place.repo.root();
    let file = place.file();
    let changed = json!([{"start": 2, "end": 2, "kind": "changed"}]);
    open(&mut session, &file);
    git(&mut session, "git.status", json!({})).unwrap();
    let marks = new_marks(&mut session, &[]).unwrap();
    assert_eq!(marks["marks"], changed, "before there is a pipe");

    put(&root);
    let reload = |session: &mut Session, text: &str| {
        place.repo.write("f.txt", text.as_bytes());
        call(session, "doc.reload", json!({"path": file}));
    };
    let before = marks_jobs(&mut session);
    reload(&mut session, "one\n2\nthree\n");
    let error = new_marks(&mut session, &before).unwrap_err();
    assert_timed_out(&error, limit);
    place.gits.assert_none_left("after the change marks");

    // Not for the same file, nor for another one of that work tree.
    let after = marks_jobs(&mut session);
    reload(&mut session, "one\n22\nthree\n");
    open(&mut session, &place.repo.path("keep.txt"));
    call(&mut session, "doc.info", json!({}));
    assert_eq!(marks_jobs(&mut session), after, "asked again");

    // Another work tree is not concerned.
    let other = Place::new("oth");
    open(&mut session, &other.file());
    git(&mut session, "git.status", json!({})).unwrap();
    let marks = new_marks(&mut session, &after).unwrap();
    assert_eq!(marks["path"], other.file());
    assert_eq!(marks["marks"], changed, "in another work tree");

    // Nor does a command that failed there change it. Git reads a file, and
    // so looks for its attributes, when its time is not the one in the index.
    let keep = File::options().append(true).open(root.join("keep.txt"));
    let earlier = SystemTime::now() - Duration::from_secs(3600);
    keep.unwrap().set_modified(earlier).unwrap();
    let after = marks_jobs(&mut session);
    open(&mut session, &file);
    let error = git(&mut session, "git.status", json!({})).unwrap_err();
    assert_timed_out(&error, limit);
    reload(&mut session, "one\n222\nthree\n");
    assert_eq!(marks_jobs(&mut session), after, "after a failed command");

    take_away(&root);
    reload(&mut session, CHANGED);
    assert_eq!(marks_jobs(&mut session), after, "before a command");
    git(&mut session, "git.status", json!({})).unwrap();
    let mut of_the_file = Vec::new();
    for job in marks_jobs(&mut session) {
        if !after.contains(&job) {
            let marks = end_of(&mut session, &job).unwrap();
            if marks["path"] == file.as_str() {
                of_the_file.push(marks["marks"].clone());
            }
        }
    }
    assert_eq!(of_the_file, [changed], "after a command that succeeded");
}

#[test]
fn the_change_marks_end_at_a_pipe_that_the_configuration_includes_and_rest() {
    let take_away = |root: &Path| std::fs::write(root.join(".git/more"), "").unwrap();
    let take_away = |root: &Path| {
        std::fs::remove_file(root.join(".git/more")).unwrap();
        take_away(root);
    };
    assert_marks_rest("mai", include_a_pipe, take_away, LIMITS.question);
}

#[test]
fn the_change_marks_end_at_a_pipe_in_the_place_of_gitattributes_and_rest() {
    let put = |root: &Path| pipe(&root.join(".gitattributes"));
    let take_away = |root: &Path| std::fs::remove_file(root.join(".gitattributes")).unwrap();
    assert_marks_rest("maa", put, take_away, LIMITS.idle);
}

/// The text whose marks were given up gets them then, without a reload.
#[test]
fn a_text_whose_change_marks_were_ended_gets_them_after_a_command() {
    let mut session = session_with(LIMITS);
    let place = Place::new("mat");
    let file = place.file();
    open(&mut session, &place.repo.path("keep.txt"));
    git(&mut session, "git.status", json!({})).unwrap();
    new_marks(&mut session, &[]).unwrap();
    let attributes = place.repo.root().join(".gitattributes");
    pipe(&attributes);
    let before = marks_jobs(&mut session);
    open(&mut session, &file);
    let error = new_marks(&mut session, &before).unwrap_err();
    assert_timed_out(&error, LIMITS.idle);

    std::fs::remove_file(attributes).unwrap();
    let before = marks_jobs(&mut session);
    git(&mut session, "git.status", json!({})).unwrap();
    let mut marked = Vec::new();
    for job in marks_jobs(&mut session) {
        if !before.contains(&job) {
            marked.push(end_of(&mut session, &job).unwrap()["path"].clone());
        }
    }
    assert!(marked.contains(&json!(file)), "{marked:?}");
}
