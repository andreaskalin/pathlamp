//! `git.status` when git's output is cut at 64 MiB: the job still
//! succeeds, with what was read, and says `truncated`. Git here is a
//! stub first on `PATH` that writes a branch header and then about
//! 70 MB of untracked-file records, so this binary holds this one test
//! only: it sets `PATH` for the process.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use codeless_core::Session;
use git_support::fresh_dir;
use serde_json::json;

#[test]
fn output_cut_at_the_limit_is_listed_as_far_as_it_goes_and_says_truncated() {
    let bin = fresh_dir("status-stream-stub");
    let git = bin.join("git");
    // Records of 1004 bytes: `?? ` and a 1000-character name, then NUL.
    fs::write(
        &git,
        "#!/bin/sh\n\
         printf '## main\\0'\n\
         name=$(/usr/bin/head -c 1000 /dev/zero | /usr/bin/tr '\\0' a)\n\
         /usr/bin/yes \"?? $name\" | /usr/bin/tr '\\n' '\\0' | /usr/bin/head -c 70000000\n",
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    // SAFETY: the only test of this binary; no other thread reads `PATH`
    // while it is set, git is found through it afterwards.
    unsafe { std::env::set_var("PATH", &bin) };

    let mut session = Session::new();
    let handle = session.dispatch("git.status", json!({})).unwrap();
    let result = session
        .wait_job(
            handle["job"].as_str().unwrap(),
            Some(Duration::from_secs(120)),
        )
        .unwrap_or_else(|e| panic!("git.status: {e:?}"));
    assert_eq!(result.get("truncated"), Some(&json!(true)));
    assert_eq!(result["path"], "results:git.status");
    let entries = result["entries"].as_array().unwrap();
    // 64 MiB holds 66 841 whole records; the cut one may or may not be
    // listed.
    assert!(entries.len() >= 66_841, "{} entries", entries.len());
    assert!(entries.iter().all(|e| e["status"] == "untracked"));
    let _ = fs::remove_dir_all(bin);
}
