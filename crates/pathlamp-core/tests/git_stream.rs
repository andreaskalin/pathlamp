//! How much of git's stdout is kept: 2 MiB of it is, whole. (The limit
//! is 64 MiB; reading that much would cost the suite seconds, so what
//! is checked is that the limit is not a small one.) Git here is a stub
//! first on `PATH`, so this binary holds this one test only: it sets
//! `PATH` for the process.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::time::Duration;

use git_support::{Repo, stub_git};
use pathlamp_core::Session;
use serde_json::json;

#[test]
fn two_mebibytes_of_stdout_are_kept_whole() {
    let repo = Repo::new("stream-stub");
    let bin = repo.base().join("bin");
    fs::create_dir(&bin).unwrap();
    stub_git(&bin, "/usr/bin/yes abcdefghi | /usr/bin/head -c 2097152\n");
    // SAFETY: the only test of this binary; no other thread reads `PATH`
    // while it is set, git is found through it afterwards.
    unsafe { std::env::set_var("PATH", &bin) };
    std::env::set_current_dir(repo.root()).unwrap();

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
