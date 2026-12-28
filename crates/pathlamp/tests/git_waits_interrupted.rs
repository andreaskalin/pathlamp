//! Ctrl-C ends `pathlamp serve --headless` in a terminal, by the signal
//! itself, and leaves no git behind that waits for a pipe
//! (git-waits-on-a-pipe); and a client that waits for that git does not
//! keep the server from ending. The other ways to end are in `git_waits_ended`.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../../pathlamp-core/tests/git_waits_support/mod.rs"]
mod git_waits_support;

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use git_waits_support::{Gits, SOON, put_git_in, status_waits};
use pathlamp_platform::signals::{Signal, send};

/// Has `serve` start a git that waits, for a client that waits for its job
/// if `client_waits`, and does `end` to the server; how it ended, and how
/// long that took. No git is left then.
#[track_caller]
fn end_of_the_server(client_waits: bool, end: Signal) -> (ExitStatus, Duration) {
    let mut repo = Repo::new("int");
    let base = repo.base().to_owned();
    common::assert_fits(&base, "/run/pathlamp/t1.sock");
    repo.write("f.txt", b"one\n");
    repo.commit("Add f");
    status_waits(&repo.root(), "f.txt");
    for sub in ["home", "run", "bin"] {
        fs::create_dir(base.join(sub)).unwrap();
    }
    put_git_in(&base.join("bin"));
    let gits = Gits::new(&base);
    let path = std::env::var("PATH").unwrap();
    let pathlamp = |args: &[&str]| -> Command {
        let mut command = common::pathlamp();
        clear_git_variables(&mut command);
        command
            .args(args)
            .current_dir(repo.root())
            .env("PATH", format!("{}:{path}", base.join("bin").display()))
            .env("HOME", base.join("home"))
            .env("XDG_RUNTIME_DIR", base.join("run"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    };

    let mut server = pathlamp(&["serve", "--headless", "--session", "t1", "--size", "100x24"])
        .spawn()
        .unwrap();
    let give_up = Instant::now() + SOON;
    let mut ask = pathlamp(&["ctl", "--session", "t1", "git.status"]);
    while !ask.status().unwrap().success() {
        assert!(Instant::now() < give_up, "no session");
        std::thread::sleep(Duration::from_millis(20));
    }
    gits.wait_for("status");
    let mut client = client_waits.then(|| {
        let args = ["ctl", "--session", "t1", "git.status", "--wait"];
        let client = pathlamp(&args).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        client
    });
    let started = Instant::now();
    send(server.id(), end).unwrap();
    let status = server.wait().unwrap();
    let took = started.elapsed();
    gits.assert_none_left("the server");
    if let Some(client) = &mut client {
        client.wait().unwrap();
    }
    (status, took)
}

#[test]
fn the_server_leaves_no_git_after_sigint_and_ends_by_it() {
    let (status, _) = end_of_the_server(false, Signal::Int);
    let told = status.signal().map(|number| 128 + number);
    assert_eq!(told, Some(Signal::Int.exit_status()), "{status:?}");
}

/// The job does not end before the server does; at most the five seconds
/// that every connection has to get its answer may pass.
#[test]
fn a_client_that_waits_for_a_git_does_not_keep_the_server() {
    let (status, took) = end_of_the_server(true, Signal::Term);
    assert_eq!(status.code(), Some(0), "{status:?}");
    assert!(took < Duration::from_secs(8), "{took:?}");
    let (status, took) = end_of_the_server(true, Signal::Hup);
    assert_eq!(status.signal().map(|number| 128 + number), Some(129));
    assert!(took < Duration::from_secs(2), "{took:?}");
}
