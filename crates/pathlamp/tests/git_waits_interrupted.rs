//! Ctrl-C ends `pathlamp serve --headless` in a terminal, by the signal
//! itself, and leaves no git behind that waits for a pipe
//! (git-waits-on-a-pipe). The other ways to end are in `git_waits_ended`.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../../pathlamp-core/tests/git_waits_support/mod.rs"]
mod git_waits_support;

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use git_waits_support::{Gits, SOON, pipe, put_git_in};
use pathlamp_platform::signals::{Signal, send};

#[test]
fn the_server_leaves_no_git_after_sigint_and_ends_by_it() {
    let mut repo = Repo::new("int");
    let base = repo.base().to_owned();
    common::assert_fits(&base, "/run/pathlamp/t1.sock");
    repo.write("f.txt", b"one\n");
    repo.commit("Add f");
    pipe(&repo.root().join(".gitattributes"));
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
    send(server.id(), Signal::Int).unwrap();
    let signal = server.wait().unwrap().signal();
    assert_eq!(
        signal.map(|number| 128 + number),
        Some(Signal::Int.exit_status())
    );
    gits.assert_none_left("the server, SIGINT");
}
