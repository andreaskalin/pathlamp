//! `git.blame` of a file git tracks but this process cannot read: the
//! worker reads the file before git runs, and the job ends with the
//! read's error, `1003 doc.unreadable`, and opens no document.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use git_support::Repo;
use pathlamp_core::Session;
use serde_json::json;

#[test]
fn a_tracked_file_that_cannot_be_read_ends_the_job_1003_unreadable_and_opens_nothing() {
    let mut repo = Repo::new("blame-unreadable");
    repo.write("secret.txt", b"one\n");
    repo.git(&["add", "secret.txt"]);
    repo.commit("add");
    let path = repo.path("secret.txt");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&path).is_ok() {
        // Running with the right to read anything: nothing to test.
        return;
    }
    let mut session = Session::new();
    let handle = session
        .dispatch("git.blame", json!({ "path": path }))
        .unwrap();
    let job = handle["job"].as_str().unwrap().to_owned();
    let error = session
        .wait_job(&job, Some(Duration::from_secs(20)))
        .unwrap_err();
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "doc.unreadable", "{error:?}");
    let listed = session.dispatch("doc.list", json!({})).unwrap();
    assert!(
        listed["documents"].as_array().unwrap().is_empty(),
        "{listed}"
    );
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
}
