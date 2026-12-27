//! When pathlamp is ending, no other git starts, and nobody is told of it
//! as of an error (git-waits-on-a-pipe). In a binary of its own: the end
//! holds for the whole process.

#![cfg(unix)]

mod git_support;

use std::time::{Duration, Instant};

use git_support::Repo;
use pathlamp_core::Session;
use pathlamp_platform::spawn::end_listed;
use serde_json::json;

#[test]
fn a_job_whose_git_is_refused_at_the_end_reports_nothing() {
    let mut repo = Repo::new("ref");
    repo.write("f.txt", b"one\n");
    repo.commit("Add f");
    let mut session = Session::new();
    let path = json!({"path": repo.path("f.txt")});
    session.dispatch("doc.open", path).unwrap();
    end_listed();
    let handle = session.dispatch("git.status", json!({})).unwrap();
    let job = handle["job"].as_str().unwrap();
    let limit = Some(Duration::from_millis(500));
    let error = session.wait_job(job, limit).unwrap_err();
    assert_eq!(error.kind(), "job.timeout", "{error:?}");
    // It can be cancelled as any other.
    session
        .dispatch("job.cancel", json!({ "job": job }))
        .unwrap();
    let error = session.wait_job(job, limit).unwrap_err();
    assert_eq!(error.kind(), "job.cancelled", "{error:?}");
    // The end of the session does not wait for another one.
    session.dispatch("git.status", json!({})).unwrap();
    let started = Instant::now();
    drop(session);
    assert!(started.elapsed() < Duration::from_secs(2));
}
