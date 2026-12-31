//! What the viewer's tests of a large file that is parsed beside the loop
//! share (release 5, large-file-parsed-beside-the-loop): files of some 270
//! KiB, and a viewer on the virtual client whose `doc.read` jobs wait at a
//! gate, beside one on a file that was parsed at once. Nothing waits on a
//! clock but the watchdogs, which only fail a test that hangs.
#![allow(dead_code, unused_imports)]

#[path = "../job_gate_common/mod.rs"]
mod job_gate_common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub use job_gate_common::{Gate, batch, ok, rows, settle, unwatched};
use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_term::ColorDepth;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The command of the job that parses.
pub const READ: &str = "doc.read";

pub const WORD: &str = "reading…";

pub const WIDE: Size = Size {
    width: 120,
    height: 20,
};

/// `line` for 0, 1, 2… until the text is over 256 KiB.
pub fn repeated(line: impl Fn(usize) -> String) -> String {
    let mut text = String::new();
    for n in 0.. {
        if text.len() > 264 * 1024 {
            break;
        }
        text.push_str(&line(n));
    }
    text
}

/// A table wider than the window, and on its first line as on every other
/// words that the screen shows of the text and of the table.
pub fn csv() -> String {
    repeated(|n| {
        format!(
            "{n},name{n},some words of {n},{}.50,{}\n",
            n * 7,
            "wide ".repeat(20)
        )
    })
}

/// Every line is a block of its own or a blank line.
pub fn markdown() -> String {
    repeated(|n| {
        format!("## Part {n}\n\nWords of *part* {n}.\n\n```\ncode of {n}\n```\n\nMore of {n}.\n\n")
    })
}

/// Functions, and between them lines that no highlighter reads.
pub fn source() -> String {
    repeated(|n| {
        let item = |i: usize| format!("/// Item {i}.\nfn item_{i}() {{\n    call({i});\n}}\n\n");
        let items: String = (20 * n..20 * (n + 1)).map(item).collect();
        format!(
            "{items}const LONG_{n}: &str = \"{}\";\n\n",
            "x".repeat(24_000)
        )
    })
}

/// One line, which `format.auto` has shown as rows.
pub fn json_text() -> String {
    let items = repeated(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}},"));
    format!("[{items}0]\n")
}

pub fn coloured() -> String {
    repeated(|n| format!("\u{1b}[32mok\u{1b}[0m step {n} \u{1b}[1;31mred {n}\u{1b}[0m end\n"))
}

/// A project with `text` as `name` and a small `other.md`.
pub fn project(name: &str, text: &str) -> (TempDir, PathBuf) {
    let tmp = tempfile::Builder::new().prefix("pl-lf-").tempdir().unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join("other.md"), "# Other\n\nbody\n\nmore\n").unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

/// What the jobs of a viewer wait for.
#[derive(Clone, Default)]
pub struct Held {
    /// The `doc.read` jobs; closed until a test opens it.
    pub reading: Gate,
    /// While true a `doc.read` job that comes through the gate panics.
    pub broken: Arc<AtomicBool>,
    /// The `doc.format` jobs; open until a test closes it.
    pub formatting: Gate,
}

fn session(held: &Held) -> Session {
    holding(job_gate_common::session(), held)
}

/// `session` with its jobs held as `held` says.
fn holding(mut session: Session, held: &Held) -> Session {
    let (wait, broken) = (held.reading.hook(), Arc::clone(&held.broken));
    session.hold_reading(move || {
        wait();
        assert!(!broken.load(Ordering::SeqCst), "the test fails this job");
    });
    session.hold_formatting(held.formatting.hook());
    let line = json!({"name": "format.max_line", "value": 1_048_576});
    session.dispatch("config.set", line).unwrap();
    session
}

fn shown(session: Session, path: &Path, size: Size, glyphs: Glyphs) -> EventLoop {
    let caps = job_gate_common::caps(ColorDepth::Rgb);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), glyphs).unwrap();
    view.draw().unwrap();
    view
}

/// A viewer on `path` whose `doc.read` jobs are held.
pub fn held(path: &Path, size: Size, glyphs: Glyphs) -> (EventLoop, Held) {
    let held = Held::default();
    held.reading.close();
    (shown(session(&held), path, size, glyphs), held)
}

/// [`held`] with the configuration file `config`, which has no issue.
pub fn held_with(config: &Path, path: &Path, size: Size, glyphs: Glyphs) -> (EventLoop, Held) {
    let spec = ConfigSpec {
        file: Some(config.to_owned()),
        ..ConfigSpec::default()
    };
    let mut session = Session::with_config(&[pathlamp_tui::register], load(spec));
    assert_eq!(session.config_issues(), []);
    session.set_cache_dir(None);
    unwatched(&mut session);
    let held = Held::default();
    held.reading.close();
    (shown(holding(session, &held), path, size, glyphs), held)
}

/// A viewer on `path`, which was parsed at once, as [`at_once`]; the
/// `doc.read` jobs of its reloads are held.
pub fn parsed(path: &Path, size: Size, glyphs: Glyphs) -> (EventLoop, Held) {
    let held = Held::default();
    held.reading.close();
    let mut session = session(&held);
    let opened = session.dispatch("doc.open", json!({ "path": path }));
    assert_ne!(opened.unwrap()["complete"], json!(false));
    (shown(session, path, size, glyphs), held)
}

/// A viewer on `path`, which the session had opened before it had a loop:
/// parsed at once.
pub fn at_once(path: &Path, size: Size, glyphs: Glyphs) -> EventLoop {
    let mut session = session(&Held::default());
    let opened = session.dispatch("doc.open", json!({ "path": path }));
    assert_ne!(opened.unwrap()["complete"], json!(false));
    shown(session, path, size, glyphs)
}

/// A key as the terminal delivers it.
pub fn key(view: &mut EventLoop, notation: &str) {
    view.sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    view.turn().unwrap();
}

pub fn keys(view: &mut EventLoop, notations: &[&str]) {
    for notation in notations {
        key(view, notation);
    }
}

pub fn status(view: &mut EventLoop) -> String {
    rows(view).pop().unwrap()
}

/// The jobs of `command`, as `(job, state)`, without a turn of the loop.
pub fn jobs(view: &mut EventLoop, command: &str) -> Vec<(String, State)> {
    let known = view.session_mut().jobs_as_known().into_iter();
    known
        .filter(|(_, of, _)| of == command)
        .map(|(job, _, state)| (job, state))
        .collect()
}

/// Lets the held jobs go; the turn that collects them has drawn the rows.
/// No key and no command is needed for it: only the loop turns.
pub fn release(view: &mut EventLoop, held: &Held) {
    held.reading.open();
    let give_up = Instant::now() + Duration::from_secs(60);
    // The end of a job is an event, so a turn always comes to its end.
    while jobs(view, READ)
        .iter()
        .any(|(_, state)| *state == State::Running)
    {
        assert!(Instant::now() < give_up, "the file was never parsed");
        view.turn().unwrap();
    }
}

/// Turns the loop until no job runs that changes what is shown.
pub fn quiet(view: &mut EventLoop) {
    for command in [READ, "doc.format", "doc.highlight", "doc.data_outline"] {
        settle(view, command);
    }
}

/// The kind and the revision of the current document.
pub fn current(view: &mut EventLoop) -> (Value, Value) {
    let info = ok(view, "doc.info", json!({}));
    (info["kind"].clone(), info["revision"].clone())
}
