//! What stays as it is when a git that gets no further is ended
//! (git-waits-on-a-pipe): a git that is slow but works goes on, an
//! ordinary repository answers, git's own errors and a large output come
//! as they did, and a cancelled job leaves no git.

#![cfg(unix)]

mod git_support;
mod git_waits_session;
mod git_waits_support;

use std::path::Path;
use std::time::{Duration, Instant};

use git_waits_session::*;
use git_waits_support::{include_a_pipe, pipe};
use pathlamp_core::GitLimits;
use serde_json::json;

#[test]
fn a_git_that_is_slow_but_works_is_not_cut_off() {
    let started = Instant::now();
    let (_place, shown) = show_with(&slow("works"));
    shown.unwrap();
    at_least_slow(started, Duration::ZERO);
}

/// Git has threads: a `git status` of many files looks at them in several
/// while the first waits. And a git that reads from a slow disk gets very
/// little time, less than a tick of the clock that `ps` shows.
#[test]
fn a_git_whose_second_thread_gets_very_little_time_is_not_cut_off() {
    let started = Instant::now();
    let (_place, shown) = show_with(&slow("barely"));
    shown.unwrap();
    at_least_slow(started, Duration::ZERO);
}

/// A filter that the reader's own configuration names, such as that of Git
/// LFS, runs as a child of git, which waits for it without any work. Here
/// it takes longer than the limit, the first time it is asked, and does
/// nothing itself.
#[test]
fn a_git_that_waits_for_a_filter_of_the_readers_is_not_cut_off() {
    let mut session = session();
    let place = Place::new("fil");
    let config = place.repo.base().join("reader.gitconfig");
    let ran = place.repo.base().join("ran");
    let filter = format!(
        "[ -e '{0}' ] || {{ : > '{0}'; sleep 6; }}; cat",
        ran.display()
    );
    std::fs::write(
        &config,
        format!("[filter \"slow\"]\n\tclean = \"{filter}\"\n"),
    )
    .unwrap();
    place.repo.write(".gitattributes", b"f.txt filter=slow\n");
    // For every call, the question what is configured with them.
    let reader = format!("export GIT_CONFIG_GLOBAL='{}'", config.display());
    place.gits.act("--no-pager", &reader);
    open(&mut session, &place.file());
    let path = json!({"path": place.file()});
    let started = Instant::now();
    git(&mut session, "git.diff", path).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(ran.exists(), "the filter did not run");
    assert!(started.elapsed() > LIMITS.idle, "it was not slow");
    let document = session.current_document().expect("the diff is open");
    let text = document.text.text();
    assert!(text.contains("-two\n+TWO\n"), "{text}");
}

#[test]
fn after_a_cancelled_job_no_git_is_left() {
    let mut session = session_with(GitLimits::default());
    type Put = fn(&Path);
    let places: [(&str, Put); 2] = [
        ("rev-parse", include_a_pipe),
        ("status", |root| pipe(&root.join(".gitattributes"))),
    ];
    for (word, put) in places {
        let place = Place::new("can");
        put(&place.repo.root());
        open(&mut session, &place.file());
        let job = start(&mut session, "git.status", json!({}));
        place.gits.wait_for(word);
        call(&mut session, "job.cancel", json!({ "job": job }));
        place.gits.assert_none_left("after the job was cancelled");
        let error = end_of(&mut session, &job).unwrap_err().expect("ended");
        assert_eq!((error.code(), error.kind()), (1005, "job.cancelled"));
    }
}

#[test]
fn the_limits_are_ten_and_thirty_seconds() {
    let limits = GitLimits::default();
    assert_eq!(limits.question, Duration::from_secs(10));
    assert_eq!(limits.idle, Duration::from_secs(30));
}

#[test]
fn an_ordinary_repository_answers() {
    let nothing = |_: &Path| {};
    assert_ends("ord", nothing, &[], LIMITS.idle);
}

#[test]
fn a_git_that_ends_with_an_error_gives_that_error() {
    let mut session = session();
    let place = Place::new("err");
    place.repo.write("new.txt", b"new\n");
    open(&mut session, &place.file());
    let new = json!({"path": place.repo.path("new.txt")});
    let error = git(&mut session, "git.blame", new).unwrap_err();
    assert_eq!((error.code(), error.kind()), (1001, "git.not_tracked"));
    let unknown = json!({"id": "1".repeat(40)});
    let error = git(&mut session, "git.show", unknown).unwrap_err();
    assert_eq!((error.code(), error.kind()), (1001, "git.unknown_commit"));

    let (_place, shown) = show_with("echo 'fatal: no more' >&2; exit 3");
    let error = shown.unwrap_err();
    assert_eq!((error.code(), error.kind()), (1000, "git.failed"));
    assert_eq!(
        error.message(),
        "git ended with exit status 3: fatal: no more"
    );
    let (_place, shown) = show_with("kill -9 $$");
    let error = shown.unwrap_err();
    assert_eq!((error.code(), error.kind()), (1000, "git.failed"));
    assert!(error.message().contains("signal 9"), "{error:?}");
}

#[test]
fn a_large_output_is_read_whole() {
    let mut session = session();
    let mut place = Place::new("lar");
    let lines: String = (0..200_000)
        .map(|number| format!("line {number} of a large file\n"))
        .collect();
    place.repo.write("large.txt", lines.as_bytes());
    let id = place.repo.commit("Add a large file");
    open(&mut session, &place.file());
    let shown = git(&mut session, "git.show", json!({ "id": id })).unwrap();
    assert_eq!(shown.get("truncated"), None);
    let printed = String::from_utf8(place.repo.show(&id)).unwrap();
    let document = session.current_document().expect("the commit is open");
    // The header is shown with dates in words.
    let diff = |text: &str| text[text.find("diff --git").unwrap()..].to_owned();
    let (shown, expected) = (diff(document.text.text()), diff(&printed));
    assert!(expected.len() > 5_000_000, "{} bytes", expected.len());
    assert!(
        shown == expected,
        "{} bytes, not the {} of git's",
        shown.len(),
        expected.len()
    );
}
