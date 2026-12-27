//! The moves of the viewer to a file that has become a named pipe since it
//! was listed or left: the next match of a project search, a pick in the
//! file finder, the way back from the directory pane. Nobody typed the
//! pipe, so it is refused as `nav.back` refuses it, and not opened (story
//! process-substitution-opens). A pipe that was opened by its name is gone
//! to as before.
#![cfg(unix)]

use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 100,
    height: 16,
};

struct Fixture {
    view: EventLoop,
    root: PathBuf,
    finished: Receiver<Published>,
    _temp: tempfile::TempDir,
}

/// A viewer on `start.md` of a project that has `zork.md` as well.
fn viewing() -> Fixture {
    let temp = tempfile::Builder::new().prefix("pl-pm-").tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join("start.md"), "# Start\n").unwrap();
    fs::write(root.join("zork.md"), "# Zork\n\nneedle\n").unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let bus = session.registry().bus();
    let finished = bus.subscribe_in_process("search.finished");
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
    let start = root.join("start.md");
    view.open(start.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        root,
        finished,
        _temp: temp,
    }
}

impl Fixture {
    fn path(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    fn ask(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = mpsc::channel();
        let command = Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        };
        self.view.sender().send(command).unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    #[track_caller]
    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.ask(method, params)
            .unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    /// Turns the loop until a search has finished.
    #[track_caller]
    fn searched(&mut self) {
        let give_up = Instant::now() + Duration::from_secs(20);
        while self.finished.try_recv().is_err() {
            assert!(Instant::now() < give_up, "the search never finished");
            self.ok("rpc.ping", json!({}));
            std::thread::sleep(Duration::from_millis(5));
        }
        self.ok("rpc.ping", json!({}));
    }

    fn current(&mut self) -> Value {
        self.ok("session.info", json!({}))["current"].clone()
    }

    /// `zork.md` is a pipe from now on.
    fn becomes_a_pipe(&self) -> String {
        let path = self.path("zork.md");
        fs::remove_file(&path).unwrap();
        let made = Command::new("mkfifo").arg(&path).status().unwrap();
        assert!(made.success());
        path
    }

    #[track_caller]
    fn refused(&mut self, method: &str, params: Value, path: &str) {
        let error = match self.ask(method, params) {
            Ok(result) => panic!("{method} was not refused: {result}"),
            Err(error) => error,
        };
        assert_eq!(error["code"], 1003, "{error}");
        let says = format!("cannot read `{path}`: is a named pipe");
        assert_eq!(error["message"], says, "{error}");
        assert!(nobody_reads(path), "the pipe was opened");
    }
}

/// Whether nobody has the pipe open for reading, nor waits in an open.
fn nobody_reads(path: &str) -> bool {
    const O_NONBLOCK: i32 = if cfg!(target_os = "linux") {
        0o4000
    } else {
        0x4
    };
    let mut options = OpenOptions::new();
    let opened = options.write(true).custom_flags(O_NONBLOCK).open(path);
    opened.is_err()
}

fn hold(path: impl AsRef<Path>) -> File {
    let mut both = OpenOptions::new();
    both.read(true).write(true).open(path).unwrap()
}

#[test]
fn the_next_match_in_a_file_that_has_become_a_pipe_is_refused() {
    let mut on = viewing();
    on.ok("search.tree", json!({"pattern": "needle"}));
    on.searched();
    let path = on.becomes_a_pipe();
    let next = json!({"target": "result", "direction": "next"});
    on.refused("view.goto", next.clone(), &path);
    // The reader opens it by its name: then it is a document like others.
    let mut writer = hold(&path);
    std::io::Write::write_all(&mut writer, b"# Zork\n\nneedle\n").unwrap();
    on.ok("doc.open", json!({ "path": path }));
    let give_up = Instant::now() + Duration::from_secs(20);
    while on.ok("doc.text", json!({ "path": path }))["text"] != "# Zork\n\nneedle\n" {
        assert!(Instant::now() < give_up, "the pipe was never read");
        std::thread::sleep(Duration::from_millis(10));
    }
    on.ok("doc.open", json!({"path": on.path("start.md")}));
    on.ok("view.goto", next);
    assert_eq!(on.current(), *path);
}

#[test]
fn a_pick_in_the_finder_of_a_file_that_has_become_a_pipe_is_refused() {
    let mut on = viewing();
    on.ok("prompt.open", json!({"kind": "files"}));
    on.searched();
    on.ok("prompt.edit", json!({"action": "insert", "text": "zork"}));
    let path = on.becomes_a_pipe();
    on.refused("prompt.accept", json!({}), &path);
    assert_eq!(on.current(), *on.path("start.md"));
}

#[test]
fn the_way_back_from_the_directory_pane_to_a_pipe_is_refused() {
    let mut on = viewing();
    let path = on.path("zork.md");
    on.ok("doc.open", json!({ "path": path }));
    on.ok("pane.open", json!({"name": "dir"}));
    on.ok("doc.close", json!({ "path": path }));
    on.becomes_a_pipe();
    on.refused("pane.focus", json!({"name": "document"}), &path);
}
