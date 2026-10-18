//! `g d` on a name the open documents do not define, before the
//! project is indexed: the answer is 1001, `no definition of … yet:
//! the project is not indexed`, and the key starts `sym.index`. When
//! that job is done the viewer asks again by itself, unless a key was
//! pressed meanwhile, so the first `g d` in a session does what the
//! second one does (story reask-not-made, release 2).
//!
//! The project is a throwaway one: a `README.md` that names `rust`,
//! and `crates/h/tests/lazy.rs` that defines `fn rust()`, once. The
//! tests wait for `sym.finished` on the bus, never for a time; keys
//! sent "meanwhile" are sent with `g d`, before the loop turns.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 120,
    height: 20,
};

const README: &str = "\
# codeless

A read-only terminal viewer and navigator for markdown and source code:
`less` for agentic coding, where the human mostly reads. Rust, single
binary, useful with zero configuration, scriptable from any language
through one command API.

## Building

Requires Rust 1.88 or newer. Building will use the specific toolchain
version pinned in `rust-toolchain.toml`.
";

/// The line of `README` with `rust` on it, and a column inside the name.
const LINE: usize = 11;
const COL: usize = 20;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// The project and a cache directory of its own.
fn project() -> (PathBuf, PathBuf) {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir().join(format!(
        "codeless-tui-reask-not-found-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let dir = base.join("p");
    let cache = base.join("cache");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::create_dir_all(dir.join("crates/h/tests")).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("README.md"), README).unwrap();
    std::fs::write(dir.join("rust-toolchain.toml"), "[toolchain]\n").unwrap();
    std::fs::write(
        dir.join("crates/h/tests/lazy.rs"),
        "use x;\n\n#[test]\nfn rust() {}\n",
    )
    .unwrap();
    (dir, cache)
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

/// Turns the loop until a `sym.finished` has been collected, and
/// returns its state.
fn until_finished(view: &mut EventLoop, finished: &Receiver<Published>) -> String {
    loop {
        if let Ok(event) = finished.try_recv() {
            return event.data["state"].as_str().unwrap().to_owned();
        }
        view.turn().unwrap();
    }
}

/// Another session indexes the project into `cache` and is gone.
fn index_on_disk(dir: &Path, cache: &Path) {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(Some(cache.to_path_buf()));
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    ok(
        &mut view,
        "sym.index",
        json!({"path": dir.to_str().unwrap()}),
    );
    assert_eq!(until_finished(&mut view, &finished), "done");
}

struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
}

/// A fresh viewer on the project's `README.md`, the column cursor on
/// `rust`, every job the opening started collected.
fn viewer(dir: &Path, cache: &Path) -> Viewer {
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    session.set_cache_dir(Some(cache.to_path_buf()));
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("sym.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(dir.join("README.md").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    loop {
        let jobs = ok(&mut view, "job.list", json!({}));
        if jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|job| job["state"] != "running")
        {
            break;
        }
        std::thread::yield_now();
    }
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(&mut view, "view.cursor", json!({"line": LINE, "col": COL}));
    Viewer { view, finished }
}

impl Viewer {
    /// Sends keys, without turning.
    fn keys(&mut self, notations: &[&str]) {
        for notation in notations {
            self.view
                .sender()
                .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
                .unwrap();
        }
    }

    /// `keys`, then the loop turned until the index job is collected.
    fn ask_and_wait(&mut self, keys: &[&str]) {
        self.keys(keys);
        assert_eq!(until_finished(&mut self.view, &self.finished), "done");
    }

    /// The session's location: the file's name and the line.
    fn here(&mut self) -> (String, u64) {
        let location = &ok(&mut self.view, "session.info", json!({}))["location"];
        let path = location["path"].as_str().unwrap();
        (
            path.rsplit('/').next().unwrap().to_owned(),
            location["pos"]["line"].as_u64().unwrap(),
        )
    }

    fn history_len(&mut self) -> usize {
        ok(&mut self.view, "nav.history", json!({}))["entries"]
            .as_array()
            .unwrap()
            .len()
    }

    /// The status line of the screen.
    fn status(&mut self) -> String {
        let rendered = ok(&mut self.view, "view.render", json!({}));
        rendered["lines"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap()
            .trim_end()
            .to_owned()
    }

    /// After `g d` and the index: at the one definition, with the
    /// count on the status line, and `nav.back` returns to the key.
    fn assert_jumped_and_back(&mut self) {
        let before = self.history_len();
        self.ask_and_wait(&["g", "d"]);
        assert_eq!(self.here(), ("lazy.rs".to_owned(), 4));
        let status = self.status();
        assert!(status.contains("indexed: 1 definition"), "{status}");
        assert_eq!(self.history_len(), before + 1);
        ok(&mut self.view, "nav.back", json!({}));
        assert_eq!(self.here(), ("README.md".to_owned(), LINE as u64));
    }
}

#[test]
fn with_no_index_on_disk_the_one_definition_is_shown_once_indexed() {
    let (dir, cache) = project();
    let mut viewer = viewer(&dir, &cache);
    viewer.assert_jumped_and_back();
}

#[test]
fn with_the_index_on_disk_not_loaded_the_one_definition_is_shown_once_indexed() {
    let (dir, cache) = project();
    index_on_disk(&dir, &cache);
    let mut viewer = viewer(&dir, &cache);
    viewer.assert_jumped_and_back();
}

#[test]
fn a_key_pressed_meanwhile_still_cancels_the_re_ask() {
    let (dir, cache) = project();
    let mut viewer = viewer(&dir, &cache);
    let before = viewer.history_len();
    viewer.ask_and_wait(&["g", "d", "j"]);
    assert_eq!(viewer.here().0, "README.md");
    assert_eq!(viewer.history_len(), before);
}
