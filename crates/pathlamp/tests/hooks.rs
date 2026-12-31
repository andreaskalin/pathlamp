//! Hooks as a black box: a `[hooks."doc.opened"]` declaration in the
//! configuration of a real `pathlamp serve --headless`, triggered by
//! `pathlamp ctl doc.open`, its program's `commands` output acted on by
//! the session's own loop.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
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
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-hk-", "/run/pathlamp/u1.sock");
        for sub in ["run", "config", "bin", "work"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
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

    /// `pathlamp ARGS` in the working directory `work`, with this
    /// runtime directory and a `PATH` of the system's own programs.
    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("PATH", "/usr/bin:/bin")
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .current_dir(self.path("work"));
        command
    }

    /// `pathlamp ctl --session u1 ARGS`.
    fn ctl(&self, args: &[&str]) -> Output {
        let mut command = self.pathlamp(&["ctl", "--session", SESSION]);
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

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A running `serve --headless` reading `config/config.toml`, killed on
/// drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let config = scratch.path("config").join("config.toml");
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .pathlamp(&[
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "100x30",
            ])
            .env("PATHLAMP_CONFIG", &config)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("pathlamp")
            .join(format!("{SESSION}.sock"));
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

#[test]
fn a_doc_opened_hook_runs_in_the_server_s_loop_with_the_file_just_opened() {
    let scratch = Scratch::new();
    let program = scratch.program(
        "on-open",
        "printf 'mark.set name=A path=%s line=2\\n' \"$PATHLAMP_FILE\"",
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

/// A hook that asks back is answered about the parsed document, whether a
/// job parsed it or the opening did; and it is told of no reload.
#[test]
fn a_hook_that_asks_back_with_ctl_finds_a_large_file_parsed() {
    let part = "# Part\n\nSome *words* and a [link](other.md).\n\n";
    let large = part.repeat(300 * 1024 / part.len());
    let mut almost_large = large.clone();
    almost_large.truncate(256 * 1024 - 1);
    for (text, revision) in [(large, 2), (almost_large, 1)] {
        let scratch = Scratch::new();
        let answers = scratch.path("answers");
        let reloaded = scratch.path("reloaded");
        let ctl = format!("'{}' ctl", env!("CARGO_BIN_EXE_pathlamp"));
        let asking = scratch.program(
            "on-open",
            &format!(
                "{{ {ctl} doc.info; {ctl} doc.outline; }} > '{0}.new'\nmv '{0}.new' '{0}'",
                answers.display()
            ),
        );
        let telling = scratch.program("on-reload", &format!("echo > '{}'", reloaded.display()));
        scratch.config(
            "config.toml",
            &format!(
                "[hooks.\"doc.opened\"]\nrun = \"{asking}\"\n\
                 [hooks.\"doc.reloaded\"]\nrun = \"{telling}\"\n"
            ),
        );
        let document = scratch.path("work").join("big.md");
        fs::write(&document, text).unwrap();
        let _server = Server::start(&scratch);
        scratch.call(&["doc.open", &format!("path={}", document.display())]);
        let answers = until("the hook's answers", || fs::read_to_string(&answers).ok());
        let answers = serde_json::Deserializer::from_str(&answers).into_iter::<Value>();
        let answers: Vec<Value> = answers.map(Result::unwrap).collect();
        let [info, outline] = &answers[..] else {
            panic!("{answers:?}");
        };
        assert_eq!(info["kind"], "markdown", "{info}");
        assert_eq!(info["revision"], revision, "{info}");
        assert_eq!(info.get("complete"), None, "{info}");
        assert_eq!(outline["complete"], true);
        assert_eq!(outline["headings"][0]["text"], "Part");
        let jobs = scratch.call(&["job.list"]);
        let jobs = jobs["jobs"].as_array().unwrap();
        assert!(jobs.iter().all(|job| job["command"] != "hook:doc.reloaded"));
        assert!(!reloaded.exists());
    }
}
