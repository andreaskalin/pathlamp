//! What a failing git's stderr a `git.failed` error carries: its first
//! 4 KiB, however much git wrote. Git here is a stub first on `PATH`,
//! so this binary holds this one test only: it sets `PATH` for the
//! process.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use codeless_core::Session;
use git_support::fresh_dir;
use serde_json::json;

#[test]
fn a_git_failed_error_keeps_the_first_4_kib_of_stderr() {
    let (_dir, bin) = fresh_dir("stderr-stub");
    let git = bin.join("git");
    // 1000 lines of 10 bytes each: 10000 bytes, more than 4096.
    fs::write(
        &git,
        "#!/bin/sh\ni=0\nwhile [ $i -lt 1000 ]; do echo 'abcdefghi' >&2; i=$((i+1)); done\nexit 3\n",
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    // SAFETY: the only test of this binary; no other thread reads `PATH`
    // while it is set, git is found through it afterwards.
    unsafe { std::env::set_var("PATH", &bin) };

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
