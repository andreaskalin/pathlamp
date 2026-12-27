//! The one test of git-waits-on-a-pipe that waits for a limit of the
//! product: the 10 seconds that a question before a call may take. The
//! others give shorter limits (`git_waits` of pathlamp-core).

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../../pathlamp-core/tests/git_waits_support/mod.rs"]
mod git_waits_support;

use std::fs;
use std::io::Read;
use std::process::Stdio;
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use git_waits_support::{Gits, include_a_pipe, put_git_in};
use serde_json::Value;

#[test]
fn run_says_after_ten_seconds_that_git_got_no_further() {
    let mut repo = Repo::new("lim");
    repo.write("f.txt", b"one\n");
    repo.commit("Add f");
    include_a_pipe(&repo.root());
    for sub in ["home", "bin"] {
        fs::create_dir(repo.base().join(sub)).unwrap();
    }
    let bin = repo.base().join("bin");
    put_git_in(&bin);
    let gits = Gits::new(repo.base());

    let mut command = common::pathlamp();
    clear_git_variables(&mut command);
    let path = std::env::var("PATH").unwrap();
    let started = Instant::now();
    let mut run = command
        .args(["run", "git.status", "--wait"])
        .current_dir(repo.root())
        .env("HOME", repo.base().join("home"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("PATH", format!("{}:{path}", bin.display()))
        .env_remove("PATHLAMP_ROOT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let status = loop {
        if let Some(status) = run.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > Duration::from_secs(30) {
            run.kill().unwrap();
            run.wait().unwrap();
            panic!("`run` had not ended after 30 s; git: {:?}", gits.there());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let took = started.elapsed();
    let mut stderr = String::new();
    run.stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert_eq!(status.code(), Some(1), "{stderr}");
    let error: Value = serde_json::from_str(&stderr).unwrap_or_else(|e| panic!("{e}: {stderr}"));
    assert_eq!(error["code"], 1005, "{error}");
    assert_eq!(error["data"]["kind"], "git.timeout", "{error}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("10"), "how long: {message}");
    assert!(took >= Duration::from_secs(10), "after {took:?}");
    gits.assert_none_left("after `run`");
}
