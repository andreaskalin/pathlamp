//! `dir.sibling` over `pathlamp ctl`, as a black box: the real binary
//! against a real `pathlamp serve --headless`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

/// A private runtime directory, removed on drop.
struct RuntimeDir(tempfile::TempDir);

impl RuntimeDir {
    fn new() -> RuntimeDir {
        let dir = common::scratch("cl-ctl-", "/pathlamp/t1.sock");
        RuntimeDir(dir)
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.0
            .path()
            .join("pathlamp")
            .join(format!("{session}.sock"))
    }

    /// `pathlamp ARGS` with this runtime directory and no
    /// `PATHLAMP_SOCKET`.
    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.0.path())
            .env_remove("PATHLAMP_SOCKET")
            .current_dir(repo_root());
        command
    }

    fn ctl(&self, args: &[&str]) -> Output {
        let mut command = self.pathlamp(&[]);
        command.arg("ctl").args(args);
        command.output().unwrap()
    }
}

/// A running `serve --headless`, killed on drop.
struct Server(Child);

impl Server {
    fn start(runtime: &RuntimeDir, session: &str) -> Server {
        let stderr = runtime.0.path().join(format!("{session}.stderr"));
        let mut command = runtime.pathlamp(&[
            "serve",
            "--headless",
            "--session",
            session,
            "--size",
            "100x30",
        ]);
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let path = runtime.socket(session);
        until("the socket to accept connections", || {
            common::assert_running(&mut server.0, &path, &stderr);
            Stream::connect(&path).ok()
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn sibling_steps_between_files_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let tmp = tempfile::Builder::new()
        .prefix("cl-sib-")
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::write(base.join("a.md"), "# a\n").unwrap();
    fs::write(base.join("b.md"), "# b\n").unwrap();
    let ctl = |args: &[&str]| -> Output {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        runtime.ctl(&full)
    };
    let a = format!("path={}", base.join("a.md").display());
    assert_eq!(ctl(&["nav.goto", &a]).status.code(), Some(0));
    let next = ctl(&["dir.sibling", "direction=next"]);
    assert_eq!(next.status.code(), Some(0), "{}", stderr(&next));
    let result: Value = serde_json::from_str(&stdout(&next)).unwrap();
    assert_eq!(
        result["location"]["path"],
        json!(base.join("b.md").to_string_lossy())
    );
    let past = ctl(&["dir.sibling", "direction=next"]);
    assert_eq!(past.status.code(), Some(1));
    let error: Value = serde_json::from_str(&stderr(&past)).unwrap();
    assert_eq!(error["code"], 1002);
    let back = ctl(&["nav.back"]);
    assert_eq!(back.status.code(), Some(0), "{}", stderr(&back));
}
