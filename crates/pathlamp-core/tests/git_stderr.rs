//! What a failing git's stderr a `git.failed` error carries: its first
//! 4 KiB, however much git wrote. Git here is a stub first on `PATH`,
//! so this binary holds this one test only: it sets `PATH` for the
//! process.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::time::Duration;

use git_support::{Repo, stub_git};
use pathlamp_core::Session;
use serde_json::json;

#[test]
fn a_git_failed_error_keeps_the_first_4_kib_of_stderr() {
    let repo = Repo::new("stderr-stub");
    let bin = repo.base().join("bin");
    fs::create_dir(&bin).unwrap();
    // 1000 lines of 10 bytes each: 10000 bytes, more than 4096.
    stub_git(
        &bin,
        "i=0\nwhile [ $i -lt 1000 ]; do echo 'abcdefghi' >&2; i=$((i+1)); done\nexit 3\n",
    );
    // SAFETY: the only test of this binary; no other thread reads `PATH`
    // while it is set, git is found through it afterwards.
    unsafe { std::env::set_var("PATH", &bin) };
    std::env::set_current_dir(repo.root()).unwrap();

    let mut session = Session::new();
    let handle = session.dispatch("git.show", json!({"id": "HEAD"})).unwrap();
    let error = session
        .wait_job(
            handle["job"].as_str().unwrap(),
            Some(Duration::from_secs(20)),
        )
        .unwrap_err();
    assert_eq!(error.kind(), "git.failed", "{error:?}");
    let stderr = error.data("stderr").and_then(|v| v.as_str()).unwrap();
    assert_eq!(stderr.len(), 4096);
    assert!(stderr.starts_with("abcdefghi\nabcdefghi\n"));
    assert!(error.message().contains("exit status 3"), "{error:?}");
}
