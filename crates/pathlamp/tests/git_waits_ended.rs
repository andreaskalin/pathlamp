//! When pathlamp ends while git waits, it leaves no git behind
//! (git-waits-on-a-pipe): the real binary, in a repository with a named
//! pipe in the place of `.gitattributes` that nobody writes to, asked for
//! `git.status` and ended in each of its ways, long before a limit of
//! git's could be what ends git.
//!
//! The ways: the key `q`, SIGTERM, SIGHUP, SIGINT and SIGQUIT in the viewer;
//! the command `session.close`, SIGTERM, SIGHUP and SIGQUIT in `serve
//! --headless`; the four signals in `run --wait`, and the end of what `run --batch` is given.
//!
//! The git is the one that writes itself down (`git_waits_support`); it is
//! looked for by its process id and the time it started.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
#[path = "../../pathlamp-core/tests/git_waits_support/mod.rs"]
mod git_waits_support;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use git_waits_support::{Gits, SOON, put_git_in, status_waits};
use pathlamp_platform::ipc::Stream;
use pathlamp_platform::signals::{Signal, send};
use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A repository with `f.txt` and the pipe, and beside it a home, a runtime
/// directory and a `bin` with the `git` that writes itself down.
struct Sandbox {
    // Dropped first: it ends what still runs in the repository.
    gits: Gits,
    repo: Repo,
}

impl Sandbox {
    fn new() -> Sandbox {
        let mut repo = Repo::new("end");
        common::assert_fits(repo.base(), "/run/pathlamp/t1.sock");
        repo.write("f.txt", b"one\ntwo\n");
        repo.commit("Add f");
        status_waits(&repo.root(), "f.txt");
        for sub in ["home", "run", "bin"] {
            fs::create_dir(repo.base().join(sub)).unwrap();
        }
        put_git_in(&repo.base().join("bin"));
        let gits = Gits::new(repo.base());
        Sandbox { gits, repo }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.repo.base().join(name)
    }

    /// What is set for pathlamp beside the environment of the tests.
    fn environment(&self) -> Vec<(String, String)> {
        let path = std::env::var("PATH").unwrap();
        let text = |name: &str| self.path(name).display().to_string();
        [
            ("PATH", format!("{}:{path}", text("bin"))),
            ("XDG_RUNTIME_DIR", text("run")),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into()
    }

    /// `pathlamp ARGS` in the work tree, with nothing on its streams.
    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        clear_git_variables(&mut command);
        command
            .args(args)
            .current_dir(self.repo.root())
            .envs(self.environment())
            .env("HOME", self.path("home"))
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    /// `pathlamp ctl --session t1 ARGS`, which must succeed.
    fn ctl(&self, args: &[&str]) {
        let mut all = vec!["ctl", "--session", "t1"];
        all.extend(args);
        let output = self.pathlamp(&all).stderr(Stdio::piped()).output().unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// Waits until the session `t1` takes connections.
    fn wait_for_session(&self) {
        let socket = self.path("run/pathlamp/t1.sock");
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            assert!(Instant::now() < give_up, "no session");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// A program that is ended when the test is over.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    fn start(command: &mut Command) -> Running {
        Running(command.spawn().unwrap())
    }

    fn signal(&self, signal: Signal) {
        send(self.0.id(), signal).unwrap();
    }

    /// Waits until it has ended.
    #[track_caller]
    fn wait(&mut self) -> ExitStatus {
        let give_up = Instant::now() + SOON;
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < give_up, "pathlamp has not ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Views `f.txt`, asks for `git.status`, does `end` to the viewer while git
/// waits, and looks that both are gone.
#[track_caller]
fn assert_viewer_leaves_none(what: &str, end: impl FnOnce(&Harness)) {
    let sandbox = Sandbox::new();
    let options = Options {
        env: sandbox.environment(),
        no_query: false,
        ..Options::default()
    };
    let file = sandbox.repo.path("f.txt");
    let viewer = Harness::spawn(
        "/bin/sh",
        &[
            "-c",
            "ulimit -c 0; exec \"$0\" --no-query --session t1 \"$1\"",
            env!("CARGO_BIN_EXE_pathlamp"),
            &file,
        ],
        Size { cols: 80, rows: 24 },
        options,
    )
    .unwrap();
    viewer
        .wait_for(|screen| screen.contains("two"), TIMEOUT)
        .unwrap();
    sandbox.ctl(&["git.status"]);
    let git = sandbox.gits.wait_for("status");
    end(&viewer);
    viewer.wait_exit(SOON).unwrap();
    sandbox
        .gits
        .assert_none_left(&format!("the viewer, {what}, git was {}", git.pid));
}

#[test]
fn the_viewer_leaves_no_git_after_q() {
    assert_viewer_leaves_none("q", |viewer| viewer.send_keys("q").unwrap());
}

#[test]
fn the_viewer_leaves_no_git_after_sigterm() {
    assert_viewer_leaves_none("SIGTERM", |viewer| viewer.signal(Signal::Term).unwrap());
}

#[test]
fn the_viewer_leaves_no_git_after_sighup() {
    assert_viewer_leaves_none("SIGHUP", |viewer| viewer.signal(Signal::Hup).unwrap());
}

#[test]
fn the_viewer_leaves_no_git_after_sigint() {
    assert_viewer_leaves_none("SIGINT", |viewer| viewer.signal(Signal::Int).unwrap());
}

#[test]
fn the_viewer_leaves_no_git_after_sigquit() {
    assert_viewer_leaves_none("SIGQUIT", |viewer| viewer.signal(Signal::Quit).unwrap());
}

const SERVE: [&str; 6] = ["serve", "--headless", "--session", "t1", "--size", "100x24"];

/// The same for `serve --headless`.
#[track_caller]
fn assert_server_leaves_none(what: &str, end: impl FnOnce(&Sandbox, &Running)) {
    let sandbox = Sandbox::new();
    let mut server = Running::start(&mut sandbox.pathlamp(&SERVE));
    sandbox.wait_for_session();
    sandbox.ctl(&["git.status"]);
    sandbox.gits.wait_for("status");
    end(&sandbox, &server);
    server.wait();
    sandbox
        .gits
        .assert_none_left(&format!("the server, {what}"));
}

#[test]
fn the_server_leaves_no_git_after_session_close() {
    assert_server_leaves_none("session.close", |sandbox, _| {
        sandbox.ctl(&["session.close"]);
    });
}

#[test]
fn the_server_leaves_no_git_after_sigterm() {
    assert_server_leaves_none("SIGTERM", |_, server| server.signal(Signal::Term));
}

#[test]
fn the_server_leaves_no_git_after_sighup() {
    assert_server_leaves_none("SIGHUP", |_, server| server.signal(Signal::Hup));
}

/// It ends by the signal itself, as it does for SIGHUP.
#[test]
fn the_server_leaves_no_git_after_sigquit() {
    use std::os::unix::process::ExitStatusExt;

    let sandbox = Sandbox::new();
    let mut command = common::without_core(&sandbox.pathlamp(&SERVE));
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut server = Running::start(&mut command);
    sandbox.wait_for_session();
    sandbox.ctl(&["git.status"]);
    sandbox.gits.wait_for("status");
    server.signal(Signal::Quit);
    let status = server.wait();
    let told = status.signal().map(|number| 128 + number);
    assert_eq!(told, Some(Signal::Quit.exit_status()), "{status:?}");
    sandbox.gits.assert_none_left("the server, SIGQUIT");
}

/// The same for `run --wait`, which its caller sees ended by the signal
/// itself, as before: a shell that runs a script stops it after Ctrl-C only
/// then, and not for an exit status of 130.
#[track_caller]
fn assert_run_leaves_none(signal: Signal) {
    use std::os::unix::process::ExitStatusExt;

    let sandbox = Sandbox::new();
    let command = sandbox.pathlamp(&["run", "git.status", "--wait"]);
    let mut command = common::without_core(&command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut run = Running::start(&mut command);
    sandbox.gits.wait_for("status");
    run.signal(signal);
    let status = run.wait();
    let told = status.signal().map(|number| 128 + number);
    assert_eq!(told, Some(signal.exit_status()), "{status:?}");
    sandbox
        .gits
        .assert_none_left(&format!("`run --wait`, {signal:?}"));
}

#[test]
fn run_leaves_no_git_after_sigint() {
    assert_run_leaves_none(Signal::Int);
}

#[test]
fn run_leaves_no_git_after_sigterm() {
    assert_run_leaves_none(Signal::Term);
}

#[test]
fn run_leaves_no_git_after_sighup() {
    assert_run_leaves_none(Signal::Hup);
}

/// Ctrl-\\ in the terminal that `run` was started in.
#[test]
fn run_leaves_no_git_after_sigquit() {
    assert_run_leaves_none(Signal::Quit);
}

/// `run --batch` ends by itself when there is nothing more to read, also
/// while a job runs.
#[test]
fn run_leaves_no_git_when_its_batch_is_over() {
    let sandbox = Sandbox::new();
    let mut command = sandbox.pathlamp(&["run", "--batch"]);
    let mut run = Running::start(command.stdin(Stdio::piped()));
    let mut requests = run.0.stdin.take().unwrap();
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"git.status","params":{}}"#;
    writeln!(requests, "{request}").unwrap();
    sandbox.gits.wait_for("status");
    drop(requests);
    assert_eq!(run.wait().code(), Some(0));
    sandbox.gits.assert_none_left("`run --batch`");
}

/// What the reader's own command started goes on, as before.
#[test]
fn a_command_of_the_readers_outlives_the_server() {
    let sandbox = Sandbox::new();
    let program = sandbox
        .gits
        .waiting_program(&sandbox.path("bin"), "of_the_readers");
    let config = sandbox.path("config.toml");
    let text = format!("[commands.stay]\nrun = \"{}\"\n", program.display());
    fs::write(&config, text).unwrap();
    let mut command = sandbox.pathlamp(&SERVE);
    let mut server = Running::start(command.env("PATHLAMP_CONFIG", &config));
    sandbox.wait_for_session();
    sandbox.ctl(&["user.stay"]);
    let started = sandbox.gits.wait_for("of_the_readers");
    server.signal(Signal::Term);
    server.wait();
    // Time for what would end it to do so.
    std::thread::sleep(Duration::from_millis(500));
    assert!(started.is_there(), "it was ended with the server");
}

/// Whoever starts pathlamp can have it ignore a signal, as `nohup` does
/// with SIGHUP and a shell's script with SIGINT for a program in the
/// background: that goes on to hold.
#[test]
fn a_signal_that_is_ignored_from_the_start_ends_nothing() {
    let run: &[&str] = &["run", "git.status", "--wait"];
    for (args, signals) in [
        (run, &[Signal::Hup, Signal::Int][..]),
        (&SERVE, &[Signal::Hup]),
    ] {
        let sandbox = Sandbox::new();
        let pathlamp = sandbox.pathlamp(args);
        let mut command = common::command("/bin/sh");
        command
            .args(["-c", "trap '' HUP INT; exec \"$@\"", "sh"])
            .arg(pathlamp.get_program())
            .args(args)
            .current_dir(sandbox.repo.root())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for (name, value) in pathlamp.get_envs() {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        let mut running = Running::start(&mut command);
        if args == SERVE {
            sandbox.wait_for_session();
            sandbox.ctl(&["git.status"]);
        }
        let git = sandbox.gits.wait_for("status");
        for signal in signals {
            running.signal(*signal);
        }
        // Time for what would end it to do so.
        std::thread::sleep(Duration::from_millis(500));
        let ended = running.0.try_wait().unwrap();
        assert!(ended.is_none(), "{args:?}: {ended:?}");
        assert!(git.is_there(), "{args:?}: git was ended");
    }
}
