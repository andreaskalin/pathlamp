//! What the tests of the status line's `formatting…` share: large files
//! of data, and a viewer on the virtual client whose formatting job
//! waits at a gate ([`Session::hold_formatting`]) until the test says.
#![allow(dead_code, unused_imports)]

#[path = "../job_gate_common/mod.rs"]
mod job_gate_common;

#[path = "../../../../test-support/whole_file.rs"]
mod whole_file;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub use job_gate_common::{Gate, ok, rows, session, settle};
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::ColorDepth;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;
pub use whole_file::read_whole;

pub const WIDE: Size = Size {
    width: 120,
    height: 20,
};

/// One line of JSON, over the 256 KiB up to which a plan is made on the
/// spot.
pub fn large_json() -> String {
    let items: Vec<String> = (0..9_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(","))
}

/// One line of XML, over the same size.
pub fn large_xml() -> String {
    let items: String = (0..9_000)
        .map(|n| format!("<item id=\"{n}\">label {n}</item>"))
        .collect();
    format!("<items>{items}</items>\n")
}

/// JSON Lines over the same size, each line long enough to be minified.
pub fn large_jsonl() -> String {
    (0..1_500)
        .map(|n| format!("{{\"id\":{n},\"label\":\"{}\"}}\n", "x".repeat(220)))
        .collect()
}

/// A directory, a project root, with `text` as `name` and a small
/// `other.md`.
pub fn project(name: &str, text: &str) -> (TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pl-fmt-")
        .tempdir()
        .unwrap();
    std::fs::create_dir_all(tmp.path().join(".git")).unwrap();
    std::fs::write(tmp.path().join("other.md"), "# Other\n\nbody\n").unwrap();
    let path = tmp.path().join(name);
    std::fs::write(&path, text).unwrap();
    (tmp, path)
}

/// A session that formats lines of any length here, as `auto` says for
/// `format.auto`.
fn configured(auto: bool) -> Session {
    let mut session = session();
    let mut set = |name: &str, value: Value| {
        session
            .dispatch("config.set", json!({"name": name, "value": value}))
            .unwrap();
    };
    set("format.max_line", json!(1_048_576));
    if !auto {
        set("format.auto", json!("never"));
    }
    session
}

fn open(session: Session, path: &Path, size: Size, glyphs: Glyphs) -> EventLoop {
    let caps = job_gate_common::caps(ColorDepth::Rgb);
    let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
    view.open(path.to_str().unwrap(), glyphs).unwrap();
    view.draw().unwrap();
    read_whole(&mut view);
    view
}

/// A viewer on `path` whose formatting job is held.
pub fn held(path: &Path, size: Size, glyphs: Glyphs, auto: bool) -> (EventLoop, Gate) {
    let mut session = configured(auto);
    let gate = Gate::default();
    gate.close();
    session.hold_formatting(gate.hook());
    (open(session, path, size, glyphs), gate)
}

/// As [`held`] with `format.auto`, but the first job's worker panics,
/// once `fail` is opened.
pub fn failing(path: &Path, fail: Gate) -> (EventLoop, Gate) {
    let mut session = configured(true);
    let gate = Gate::default();
    gate.close();
    let (first, wait, at_fail) = (AtomicBool::new(true), gate.hook(), fail.hook());
    session.hold_formatting(move || {
        if first.swap(false, Ordering::SeqCst) {
            at_fail();
            panic!("the test fails this job");
        }
        wait();
    });
    (open(session, path, WIDE, Glyphs::Unicode), gate)
}

/// A key as the terminal delivers it.
pub fn key(view: &mut EventLoop, notation: &str) {
    view.sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    view.turn().unwrap();
}

pub fn status(view: &mut EventLoop) -> String {
    rows(view).pop().unwrap()
}

/// Lets the held job end; the turn that collects it has drawn the rows.
pub fn release(view: &mut EventLoop, gate: &Gate) {
    gate.open();
    settle(view, "doc.format");
}

/// What the formatting jobs of a viewer do: while `broken`, each worker
/// waits at `fail` and panics; else it waits at `gate`. Both gates are
/// open until a test closes them.
#[derive(Clone, Default)]
pub struct Workers {
    pub broken: Arc<AtomicBool>,
    pub fail: Gate,
    pub gate: Gate,
}

/// A viewer on `path` whose formatting jobs do as `workers` says.
pub fn working(path: &Path, workers: &Workers, auto: bool) -> EventLoop {
    let mut session = configured(auto);
    let broken = Arc::clone(&workers.broken);
    let (fail, wait) = (workers.fail.hook(), workers.gate.hook());
    session.hold_formatting(move || {
        if broken.load(Ordering::SeqCst) {
            fail();
            panic!("the test fails this job");
        }
        wait();
    });
    open(session, path, WIDE, Glyphs::Unicode)
}

/// The formatting jobs started so far, by id; the table keeps the ended
/// ones.
pub fn formatting_jobs(view: &mut EventLoop) -> Vec<String> {
    let jobs = ok(view, "job.list", json!({}));
    jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "doc.format")
        .map(|job| job["job"].as_str().unwrap().to_owned())
        .collect()
}

/// Turns the loop until `job` runs no more. One that the table has let
/// go for newer ones has ended too.
pub fn until_ended(view: &mut EventLoop, job: &str) {
    let started = Instant::now();
    let runs = |found: &Value| found["job"] == job && found["state"] == "running";
    while ok(view, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .any(runs)
    {
        assert!(started.elapsed().as_secs() < 60, "{job} never ended");
        std::thread::yield_now();
    }
}

/// Keys, commands and draws, many of each.
pub fn turn_often(view: &mut EventLoop) {
    for _ in 0..20 {
        key(view, "j");
        key(view, "k");
        ok(view, "view.info", json!({}));
        rows(view);
        view.draw().unwrap();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Cancel,
    Fail,
}

/// The first job of `view`, running and held by `workers`, is ended as
/// `end` says. A job started after it succeeds.
pub fn end_first(view: &mut EventLoop, workers: &Workers, end: End) {
    let job = formatting_jobs(view).remove(0);
    match end {
        End::Cancel => {
            ok(view, "job.cancel", json!({"job": job}));
            workers.gate.open();
        }
        End::Fail => {
            workers.fail.open();
            until_ended(view, &job);
            workers.broken.store(false, Ordering::SeqCst);
            workers.gate.open();
        }
    }
}

/// A viewer on `path` whose formatting job, asked by `format.auto` or by
/// the key `=`, was running and then ended as `end` says.
pub fn ended(path: &Path, auto: bool, end: End) -> EventLoop {
    let workers = Workers::default();
    match end {
        End::Cancel => workers.gate.close(),
        End::Fail => {
            workers.broken.store(true, Ordering::SeqCst);
            workers.fail.close();
        }
    }
    let mut view = working(path, &workers, auto);
    if !auto {
        key(&mut view, "=");
    }
    assert_eq!(formatting_jobs(&mut view).len(), 1);
    end_first(&mut view, &workers, end);
    view
}
