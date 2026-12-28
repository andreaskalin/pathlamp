//! A viewer on a small project that is not indexed, for the tests of a
//! list that fills itself in when the index is ready.
//!
//! Ordering is made by the loop's channel, as in
//! `reask_after_indexing.rs`: everything sent before the loop turns is
//! in the channel before the `sym.index` job is spawned, so before its
//! `JobFinished`. A test sends the keys that ask, what the reader does
//! meanwhile and the commands that read the partial state
//! ([`Fixture::later`]) all together, and turns afterwards. It waits
//! for `sym.finished` on the bus, never for a time.
//!
//! An answer that is not complete and still has lines comes from the
//! open documents: their highlighting jobs have brought their symbols,
//! and the other files of the project wait for the index.
//!
//! Callers and callees have lines only where a tree-sitter grammar says
//! where a function begins and ends ([`Fixture::has_extents`]). A test
//! that needs such a line does nothing in a build without it. The
//! workspace's build has it; this crate alone is tested with it by
//! `--features pathlamp-core/tree-sitter`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use pathlamp_core::Session;
use pathlamp_core::command::{Error, Event as Published};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 240,
    height: 14,
};

/// The document the reader starts in, at line 4.
pub const MAIN_RS: &str = "\
fn helper() {}

fn main() {
    helper();
}
";

/// A file that is not open: only the index reads it. It calls
/// `helper`, alone calls `leaf`, and has a `main` of its own.
pub const OTHER_RS: &str = "\
fn other() {
    helper();
    leaf();
}

fn main() {
    other();
}
";

/// A second open document, after `other.rs` in a list, so that the
/// entry of the partial list moves down in the complete one.
pub const ZZ_RS: &str = "\
fn last() {
    helper();
}

fn main() {
    last();
}
";

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            mouse: Some(true),
            ..Overrides::default()
        },
    )
    .caps
}

pub type Reply = Receiver<Result<Value, Error>>;

pub struct Fixture {
    pub view: EventLoop,
    pub dir: PathBuf,
    finished: Receiver<Published>,
    _tmp: tempfile::TempDir,
}

/// The usual project, `main.rs` shown and nothing else open.
pub fn fixture() -> Fixture {
    build(&[("main.rs", MAIN_RS), ("other.rs", OTHER_RS)], &[])
}

/// The project with `zz.rs` open behind `main.rs`.
pub fn two_open() -> Fixture {
    build(
        &[
            ("main.rs", MAIN_RS),
            ("other.rs", OTHER_RS),
            ("zz.rs", ZZ_RS),
        ],
        &["zz.rs"],
    )
}

/// A viewer on `main.rs` of a project of its own (a `.git` directory,
/// no cache directory) with `files`, those of `behind` opened first,
/// the column cursor on the call of `helper` on line 4 of `main.rs`.
pub fn build(files: &[(&str, &str)], behind: &[&str]) -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-list-fill-")
        .tempdir()
        .unwrap();
    std::fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    for name in behind.iter().chain(&["main.rs"]) {
        view.open(dir.join(name).to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
        view.draw().unwrap();
        // The highlighting job of the file brings its symbols.
        loop {
            let jobs = ok(&mut view, "job.list", json!({}));
            let highlighting: Vec<&Value> = jobs["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|job| job["command"] == "doc.highlight")
                .collect();
            if !highlighting.is_empty() && highlighting.iter().all(|job| job["state"] != "running")
            {
                break;
            }
            std::thread::yield_now();
        }
    }
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(&mut view, "view.cursor", json!({"line": 4, "col": 7}));
    Fixture {
        view,
        dir,
        finished,
        _tmp: tmp,
    }
}

fn send(view: &mut EventLoop, method: &str, params: Value) -> Reply {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    answer
}

pub fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let answer = send(view, method, params);
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {}", e.message()));
        }
    }
}

/// What a command sent with [`Fixture::later`] answered.
pub fn answered(reply: &Reply) -> Value {
    reply.try_recv().expect("answered").expect("succeeded")
}

/// The lines with something on them of a `doc.text` answer.
pub fn lines_of(text: &Value) -> Vec<String> {
    text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The beginnings of `lines` are `starts`, one for one.
#[track_caller]
pub fn assert_lines(lines: &[String], starts: &[&str]) {
    assert!(
        lines.len() == starts.len() && lines.iter().zip(starts).all(|(l, s)| l.starts_with(s)),
        "expected {starts:?}, got {lines:?}"
    );
}

/// The results document of `command` (`callers`, ...) for `name`.
pub fn list(command: &str, name: &str) -> String {
    format!("results:sym.{command}:{name}")
}

/// The file's name and the line of a `session.info` answer.
pub fn place_of(info: &Value) -> (String, u64) {
    let location = &info["location"];
    let path = location["path"].as_str().unwrap();
    (
        path.rsplit('/').next().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

impl Fixture {
    /// Sends keys, without turning.
    pub fn keys(&mut self, notations: &[&str]) {
        for notation in notations {
            self.view
                .sender()
                .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
                .unwrap();
        }
    }

    /// Types `text`, one key for each character, without turning.
    pub fn typed(&mut self, text: &str) {
        for c in text.chars() {
            let notation = if c == ' ' {
                "space".to_owned()
            } else {
                c.to_string()
            };
            self.keys(&[&notation]);
        }
    }

    /// `:`, `line` and `enter`, without turning.
    pub fn command(&mut self, line: &str) {
        self.keys(&[":"]);
        self.typed(line);
        self.keys(&["enter"]);
    }

    /// Binds `z` in the document context to `command`.
    pub fn bind(&mut self, command: &str) {
        ok(
            &mut self.view,
            "keys.bind",
            json!({"context": "document", "keys": "z", "command": command}),
        );
    }

    /// Sends a command as a script does, without turning.
    pub fn later(&mut self, method: &str, params: Value) -> Reply {
        send(&mut self.view, method, params)
    }

    /// Turns the loop until the index job has been collected, and the
    /// view has caught up with it.
    pub fn until_indexed(&mut self) {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                assert_eq!(event.data["state"], "done");
                return;
            }
            self.view.turn().unwrap();
        }
    }

    /// Turns the loop until a `sym.*` job has ended, and returns its
    /// status.
    pub fn until_ended(&mut self) -> Value {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                return event.data;
            }
            self.view.turn().unwrap();
        }
    }

    /// Whether the build has the tree-sitter source, so that there
    /// can be callers and callees to list.
    pub fn has_extents(&mut self) -> bool {
        ok(&mut self.view, "sym.outline", json!({}))["source"] == "tree-sitter"
    }

    pub fn current(&mut self) -> String {
        ok(&mut self.view, "doc.info", json!({}))["path"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    pub fn here(&mut self) -> (String, u64) {
        place_of(&ok(&mut self.view, "session.info", json!({})))
    }

    pub fn lines(&mut self) -> Vec<String> {
        lines_of(&ok(&mut self.view, "doc.text", json!({})))
    }

    /// The text of the line the cursor is on.
    pub fn cursor_text(&mut self) -> String {
        let line = usize::try_from(self.here().1).unwrap();
        let text = ok(&mut self.view, "doc.text", json!({}));
        text["text"]
            .as_str()
            .unwrap()
            .split('\n')
            .nth(line - 1)
            .unwrap()
            .to_owned()
    }

    /// The number of history entries.
    pub fn history_len(&mut self) -> usize {
        ok(&mut self.view, "nav.history", json!({}))["entries"]
            .as_array()
            .unwrap()
            .len()
    }

    /// The rows of the screen.
    pub fn screen(&mut self) -> Vec<String> {
        ok(&mut self.view, "view.render", json!({}))["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_str().unwrap().trim_end().to_owned())
            .collect()
    }

    /// The status line of the screen.
    pub fn status(&mut self) -> String {
        self.screen().pop().unwrap()
    }
}
