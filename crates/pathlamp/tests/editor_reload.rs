//! `user.open_editor` reloads the document after the editor returns,
//! on the real binary under `serve --headless`: the editor is a stub
//! that rewrites the file, `pathlamp ctl user.open_editor --wait` waits
//! for it, and a second connection subscribed to `doc.reloaded` sees
//! the reload.

#![cfg(unix)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const SESSION: &str = "edr1";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A private directory with the configuration, a runtime directory,
/// the document and a stub editor that inserts a line at the top of the
/// file it is given; removed on drop.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("edr-", "/run/pathlamp/edr1.sock");
        fs::create_dir_all(dir.path().join("run")).unwrap();
        let scratch = Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        let mut document = String::new();
        for n in 1..=60 {
            writeln!(document, "row {n:03} of the document").unwrap();
        }
        fs::write(scratch.document(), document).unwrap();
        fs::write(scratch.path("config.toml"), "").unwrap();
        let stub = scratch.path("rewrite");
        fs::write(
            &stub,
            "#!/bin/sh\nfor a in \"$@\"; do f=$a; done\n\
             { echo inserted; cat \"$f\"; } > \"$f.new\" && mv \"$f.new\" \"$f\"\n",
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn document(&self) -> String {
        self.path("the doc.txt").display().to_string()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::command(pathlamp());
        command
            .arg("--config")
            .arg(self.path("config.toml"))
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.root)
            .env("EDITOR", self.path("rewrite"))
            .env_remove("VISUAL")
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("PATHLAMP_CONFIG")
            .current_dir(&self.root);
        command
    }
}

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

/// `serve --headless`, killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .command(&[
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "80x24",
            ])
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
        until("the socket to accept", || {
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

/// `pathlamp ctl --session edr1 ARGS`, which must succeed; its last
/// line as JSON.
fn ctl(scratch: &Scratch, args: &[&str]) -> Value {
    let output = scratch
        .command(&["ctl", "--session", SESSION])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.lines().last().unwrap()).unwrap()
}

/// A second connection subscribed to `doc.reloaded`.
struct Events {
    child: Child,
    lines: Receiver<Value>,
}

impl Events {
    fn subscribe(scratch: &Scratch) -> Events {
        let mut child = scratch
            .command(&[
                "ctl",
                "--session",
                SESSION,
                "--stream",
                "events.subscribe",
                r#"patterns=["doc.reloaded"]"#,
            ])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), json!({}));
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                let _ = tx.send(serde_json::from_str(&line).unwrap());
                line.clear();
            }
        });
        Events { child, lines }
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn an_editor_that_rewrites_the_file_gets_it_reloaded_in_a_served_session() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let document = scratch.document();
    ctl(&scratch, &["doc.open", &format!("path={document}")]);
    ctl(
        &scratch,
        &["nav.goto", &format!("path={document}"), "line=42"],
    );
    let before = ctl(&scratch, &["doc.info", &format!("path={document}")])["revision"]
        .as_u64()
        .unwrap();
    let events = Events::subscribe(&scratch);
    let result = ctl(&scratch, &["--wait", "user.open_editor"]);
    assert_eq!(result["exit"], 0, "{result}");
    let info = ctl(&scratch, &["doc.info", &format!("path={document}")]);
    assert!(info["revision"].as_u64().unwrap() > before, "{info}");
    let event = events
        .lines
        .recv_timeout(TIMEOUT)
        .expect("a doc.reloaded event");
    assert_eq!(event["params"]["name"], "doc.reloaded", "{event}");
    let stage = event["params"]["data"]["stage"].as_str().unwrap();
    assert!(stage == "exact" || stage == "text", "{event}");
}
