//! How much of git's stdout is kept: 2 MiB of it is, whole. (The limit
//! is 64 MiB; reading that much would cost the suite seconds, so what
//! is checked is that the limit is not a small one.) Git here is a stub
//! first on `PATH`, so this binary holds this one test only: it sets
//! `PATH` for the process.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use git_support::fresh_dir;
use pathlamp_core::Session;
use serde_json::json;

#[test]
fn two_mebibytes_of_stdout_are_kept_whole() {
    let (_dir, bin) = fresh_dir("stream-stub");
    let git = bin.join("git");
    fs::write(
        &git,
        "#!/bin/sh\n/usr/bin/yes abcdefghi | /usr/bin/head -c 2097152\n",
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    // SAFETY: the only test of this binary; no other thread reads `PATH`
    // while it is set, git is found through it afterwards.
    unsafe { std::env::set_var("PATH", &bin) };

    let mut session = Session::new();
    let handle = session.dispatch("git.show", json!({"id": "HEAD"})).unwrap();
    let result = session
        .wait_job(
            handle["job"].as_str().unwrap(),
            Some(Duration::from_secs(60)),
        )
        .unwrap_or_else(|e| panic!("git.show: {e:?}"));
    assert_ne!(result.get("truncated"), Some(&json!(true)), "{result}");
    let text = session
        .dispatch("doc.text", json!({"path": result["path"]}))
        .unwrap();
    assert_eq!(
        text["text"].as_str().unwrap().len(),
        2_097_152,
        "text length"
    );
}
