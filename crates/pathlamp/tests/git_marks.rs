//! The `git.marks` job as a black box, from the git processes it
//! starts: `pathlamp ctl` against a headless session over its socket,
//! over a repository built with the real `git` (the core tests'
//! `git_support`), with a home of its own and a fake `git` first on
//! `PATH` that appends each call's arguments, one call a line, to a log
//! and then runs the real git.
//!
//! What this pins of the gating (P90, the story's "Adjusted
//! 2026-12-07"): opening and reloading a file in a repository nobody
//! asked git about starts no git process at all, not even one to find
//! the repository; the first git process is the call of the command the
//! reader ran; with `git.marks` off that call is the only one. The
//! marks job's own calls are the status call and a diff that switches
//! off external diff and textconv programs.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use pathlamp_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Options every git call of pathlamp has before its subcommand.
const GLOBAL: [&str; 3] = [
    "--no-pager ",
    "-c core.quotePath=false ",
    "-c core.fsmonitor=false ",
];

/// A repository with `f.txt` committed and changed in the work tree,
/// with beside it a home, a runtime directory, a directory in no
/// repository and a `bin` holding the fake `git`.
struct Sandbox {
    repo: Repo,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let mut repo = Repo::new(name);
        common::assert_fits(repo.base(), "/run/pathlamp/t1.sock");
        repo.write("f.txt", b"one\ntwo\nthree\n");
        repo.commit("Add f");
        repo.write("f.txt", b"one\nTWO\nthree\n");
        for sub in ["home", "run", "elsewhere", "bin"] {
            fs::create_dir_all(repo.base().join(sub)).unwrap();
        }
        let sandbox = Sandbox { repo };
        sandbox.fake_git();
        sandbox
    }

    fn base(&self) -> &Path {
        self.repo.base()
    }

    fn file(&self) -> String {
        self.repo.path("f.txt")
    }

    /// `pathlamp ARGS` in `dir`, with the sandbox's home and runtime
    /// directory, `PATH` with the fake `git` first, and git's own
    /// variables cleared.
    fn pathlamp(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        clear_git_variables(&mut command);
        command
            .args(args)
            .current_dir(dir)
            .env("HOME", self.base().join("home"))
            .env("XDG_RUNTIME_DIR", self.base().join("run"))
            .env("XDG_CACHE_HOME", self.base().join("cache"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("PATH", self.path_with_fakes())
            .env_remove("PATHLAMP")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// `pathlamp ctl --session t1 ARGS`, from outside the repository.
    fn ctl(&self, args: &[&str]) -> Value {
        let mut all = vec!["ctl", "--session", "t1"];
        all.extend(args);
        let output = self
            .pathlamp(&self.base().join("elsewhere"), &all)
            .output()
            .unwrap();
        result(&output, args)
    }

    /// A fake `bin/git` that appends its arguments, joined by spaces, as
    /// one line to `git.log`, then runs the real git.
    fn fake_git(&self) {
        let real = real_git();
        let base = self.base().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             printf '%s\\n' \"$*\" >> '{base}/git.log'\n\
             exec '{real}' \"$@\"\n",
            real = real.display()
        );
        let program = self.base().join("bin/git");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn path_with_fakes(&self) -> String {
        format!(
            "{}:{}",
            self.base().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        )
    }

    /// The git calls so far, one a line; none when git never ran.
    fn all_calls(&self) -> Vec<String> {
        fs::read_to_string(self.base().join("git.log"))
            .map(|log| log.lines().map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// The git calls so far that look at files. Others may come before
    /// each: what the repository is, and what is configured there.
    fn calls(&self) -> Vec<String> {
        let mut calls = self.all_calls();
        calls.retain(|call| call.contains(" status ") || call.contains(" diff "));
        calls
    }

    /// The states of the `git.marks` jobs of `job.list`.
    fn marks_jobs(&self) -> Vec<String> {
        self.ctl(&["job.list"])["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|j| j["command"] == "git.marks")
            .map(|j| j["state"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// The real `git` on this process's `PATH`.
fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|candidate| candidate.is_file())
        .expect("git on PATH")
}

/// The result an `Output` printed, which must have succeeded.
fn result(output: &Output, args: &[&str]) -> Value {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A running `serve --headless --session t1`, killed on drop.
struct Server(Child);

impl Server {
    /// Started outside the repository.
    fn start(sandbox: &Sandbox) -> Server {
        let stderr = sandbox.base().join("server.stderr");
        let mut command = sandbox.pathlamp(
            &sandbox.base().join("elsewhere"),
            &["serve", "--headless", "--session", "t1", "--size", "100x24"],
        );
        command
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr));
        let mut server = Server(command.spawn().unwrap());
        let socket = sandbox.base().join("run/pathlamp/t1.sock");
        until("the socket to accept connections", || {
            common::assert_running(&mut server.0, &socket, &stderr);
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Opens, reloads and shows `f.txt` in the session: what a reader does
/// with no git command.
fn read_the_file(sandbox: &Sandbox) {
    let file = sandbox.file();
    sandbox.ctl(&["doc.open", &format!("path={file}")]);
    sandbox.ctl(&["doc.reload"]);
    sandbox.ctl(&["view.render"]);
    sandbox.ctl(&["doc.info"]);
}

#[test]
fn no_git_runs_until_the_reader_asks_then_the_marks_job_runs_status_and_a_plain_diff() {
    let sandbox = Sandbox::new("bin-marks");
    let _server = Server::start(&sandbox);
    read_the_file(&sandbox);
    assert_eq!(sandbox.marks_jobs(), Vec::<String>::new());
    assert_eq!(
        sandbox.all_calls(),
        Vec::<String>::new(),
        "no git on opening"
    );

    sandbox.ctl(&["git.status", "--wait"]);
    until("the git.marks job to finish", || {
        let states = sandbox.marks_jobs();
        (!states.is_empty() && states.iter().all(|s| s != "running")).then_some(())
    });
    assert_eq!(sandbox.marks_jobs(), ["done"]);

    let calls = sandbox.calls();
    assert_eq!(
        calls.len(),
        3,
        "git.status's call, then the job's: {calls:#?}"
    );
    for call in &calls {
        for option in GLOBAL {
            assert!(call.contains(option), "{option}: {call}");
        }
    }
    let subcommand = |call: &str| {
        let at = [" status ", " diff "]
            .iter()
            .find_map(|name| call.find(name));
        call[at.unwrap() + 1..].to_owned()
    };
    assert!(subcommand(&calls[0]).starts_with("status "), "{calls:#?}");
    assert!(subcommand(&calls[1]).starts_with("status "), "{calls:#?}");
    let diff = subcommand(&calls[2]);
    assert!(
        diff.starts_with("diff --no-color --no-ext-diff --no-textconv "),
        "{calls:#?}"
    );
    assert!(diff.contains(" HEAD -- "), "{calls:#?}");
    assert!(diff.ends_with("f.txt"), "{calls:#?}");
}

#[test]
fn with_git_marks_off_the_reader_s_command_is_the_only_git_call() {
    let sandbox = Sandbox::new("bin-marks-off");
    let _server = Server::start(&sandbox);
    sandbox.ctl(&["config.set", "name=git.marks", "value=false"]);
    read_the_file(&sandbox);
    sandbox.ctl(&["git.status", "--wait"]);
    read_the_file(&sandbox);
    assert_eq!(sandbox.marks_jobs(), Vec::<String>::new());
    let calls = sandbox.calls();
    assert_eq!(calls.len(), 1, "{calls:#?}");
    assert!(calls[0].contains(" status "), "{calls:#?}");
}
