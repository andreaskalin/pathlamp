//! Hooks as a black box: a `[hooks."doc.opened"]` declaration in the
//! configuration of a real `codeless serve --headless`, triggered by
//! `codeless ctl doc.open`, its program's `commands` output acted on by
//! the session's own loop.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);
const SESSION: &str = "u1";

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A private directory holding the runtime directory (`run`), the
/// configuration (`config`), fixture programs (`bin`) and a working
/// directory (`work`); removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-hooks-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["run", "config", "bin", "work"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Scratch(fs::canonicalize(dir).unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// An executable `#!/bin/sh` program at `bin/name` running `body`.
    fn program(&self, name: &str, body: &str) -> String {
        let path = self.path("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn config(&self, name: &str, text: &str) {
        fs::write(self.path("config").join(name), text).unwrap();
    }

    /// `codeless ARGS` in the working directory `work`, with this
    /// runtime directory and a `PATH` of the system's own programs.
    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("PATH", "/usr/bin:/bin")
            .env_remove("CODELESS_SOCKET")
            .env_remove("CODELESS_SESSION")
            .current_dir(self.path("work"));
        command
    }

    /// `codeless ctl --session u1 ARGS`.
    fn ctl(&self, args: &[&str]) -> Output {
        let mut command = self.codeless(&["ctl", "--session", SESSION]);
        command.args(args).output().unwrap()
    }

    /// Like [`ctl`](Scratch::ctl), the result parsed; it must succeed.
    fn call(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            text(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A running `serve --headless` reading `config/config.toml`, killed on
/// drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let config = scratch.path("config").join("config.toml");
        let child = scratch
            .codeless(&[
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "100x30",
            ])
            .env("CODELESS_CONFIG", &config)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("codeless")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept connections", || {
            assert!(server.0.try_wait().unwrap().is_none(), "exited early");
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

#[test]
fn a_doc_opened_hook_runs_in_the_server_s_loop_with_the_file_just_opened() {
    let scratch = Scratch::new();
    let program = scratch.program(
        "on-open",
        "printf 'mark.set name=A path=%s line=2\\n' \"$CODELESS_FILE\"",
    );
    scratch.config(
        "config.toml",
        &format!("[hooks.\"doc.opened\"]\nrun = \"{program}\"\nstdout = \"commands\"\n"),
    );
    let document = scratch.path("work").join("notes.txt");
    fs::write(&document, "one\ntwo\nthree\n").unwrap();
    let document = document.display().to_string();
    let _server = Server::start(&scratch);

    scratch.call(&["doc.open", &format!("path={document}")]);
    let mark = until("the hook to set the mark", || {
        let output = scratch.ctl(&["mark.get", "name=A"]);
        (output.status.code() == Some(0))
            .then(|| serde_json::from_slice::<Value>(&output.stdout).unwrap())
    });
    assert_eq!(mark["path"], document.as_str(), "{mark}");
    assert_eq!(mark["pos"]["line"], 2, "{mark}");
    let jobs = scratch.call(&["job.list"]);
    let hooks: Vec<&Value> = jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "hook:doc.opened")
        .collect();
    assert_eq!(hooks.len(), 1, "{jobs}");
}
