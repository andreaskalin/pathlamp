//! The results of a project search on the virtual client: what the
//! status line says while the search runs and once it has finished.
//!
//! The project is a throwaway tree with a `.git` directory:
//! `crates/a/main.rs` matches `fn main` on line 2, `crates/b/main.rs`
//! on lines 1 and 4 (at column 3), and `crates/c/lib.rs`, the file the
//! viewer shows first, not at all. A real search is waited for by its
//! `search.finished` on the bus, turning the loop until it has come,
//! never for a time; what a real search of three files cannot be made
//! to show (a search still running, a cancelled one) is told by events
//! published on the session's bus as the loop would publish them,
//! followed by a turn of the loop.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 80,
    height: 12,
};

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

/// The project, made anew for each test.
fn project() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-results-view-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for (file, text) in [
        ("crates/a/main.rs", "// a\nfn main() {}\n"),
        (
            "crates/b/main.rs",
            "fn main() {\n    b();\n}\n  fn main() {}\n",
        ),
        ("crates/c/lib.rs", "pub fn c() {}\n"),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::canonicalize(root).unwrap()
}

struct Fixture {
    view: EventLoop,
    root: PathBuf,
    finished: Receiver<Published>,
}

/// A viewer on `crates/c/lib.rs` of a project of its own.
fn viewing() -> Fixture {
    let root = project();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(
        root.join("crates/c/lib.rs").to_str().unwrap(),
        Glyphs::Unicode,
    )
    .unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        root,
        finished,
    }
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

/// The status line: the last row of the screen.
fn status(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines.last().unwrap().clone()
}

impl Fixture {
    /// Starts a project search of the project for `fn main`.
    fn search(&mut self) -> String {
        let handle = ok(
            &mut self.view,
            "search.tree",
            json!({"pattern": "fn main", "path": self.root}),
        );
        handle["job"].as_str().unwrap().to_owned()
    }

    /// Turns the loop until a `search.finished` has been published.
    fn wait_finished(&mut self) -> Published {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                return event;
            }
            self.view.turn().unwrap();
        }
    }

    /// Publishes `name` with `data` on the session's bus, as the loop
    /// publishes a job's events when it collects them, and turns the
    /// loop once, as it turns after collecting them.
    fn publish(&mut self, name: &str, data: Value) {
        self.view.session_mut().registry().bus().publish(name, data);
        ok(&mut self.view, "view.info", json!({}));
    }
}

// The status line.

#[test]
fn a_search_progressed_says_how_many_files_and_matches_so_far() {
    let mut fixture = viewing();
    fixture.publish(
        "search.progressed",
        json!({"job": "j90", "progress": {"files": 12, "matches": 40, "batch": []}}),
    );
    let line = status(&mut fixture.view);
    assert!(
        line.contains("searching: 12 files, 40 matches"),
        "status line: {line:?}"
    );
}

#[test]
fn a_finished_search_says_how_many_matches_in_how_many_files() {
    let mut fixture = viewing();
    fixture.search();
    fixture.wait_finished();
    let line = status(&mut fixture.view);
    assert!(
        line.contains("3 matches in 2 files"),
        "status line: {line:?}"
    );
}

#[test]
fn a_capped_search_says_where_it_stopped() {
    let mut fixture = viewing();
    ok(
        &mut fixture.view,
        "config.set",
        json!({"name": "search.result_cap", "value": 2}),
    );
    fixture.search();
    let event = fixture.wait_finished();
    assert_eq!(event.data["result"]["capped"], true, "{:?}", event.data);
    let line = status(&mut fixture.view);
    assert!(
        line.contains("capped at 2 matches"),
        "status line: {line:?}"
    );
}

#[test]
fn a_cancelled_search_says_so() {
    let mut fixture = viewing();
    fixture.publish(
        "search.progressed",
        json!({"job": "j90", "progress": {"files": 1, "matches": 2, "batch": []}}),
    );
    status(&mut fixture.view);
    fixture.publish(
        "search.finished",
        json!({"job": "j90", "command": "search.tree", "state": "cancelled"}),
    );
    let line = status(&mut fixture.view);
    assert!(line.contains("search cancelled"), "status line: {line:?}");
}

#[test]
fn the_events_of_a_file_name_search_say_nothing() {
    let mut fixture = viewing();
    fixture.publish(
        "search.progressed",
        json!({"job": "j91", "progress": {"files": 3, "batch": ["a.rs"]}}),
    );
    fixture.publish(
        "search.finished",
        json!({"job": "j91", "command": "search.files", "state": "cancelled"}),
    );
    let line = status(&mut fixture.view);
    assert!(
        !line.contains("search") && !line.contains("files"),
        "status line: {line:?}"
    );
}

#[test]
fn the_message_gives_way_to_a_later_one() {
    let mut fixture = viewing();
    fixture.search();
    fixture.wait_finished();
    assert!(status(&mut fixture.view).contains("3 matches in 2 files"));
    // A key that runs a command, which succeeds, as a key of the reader.
    fixture
        .view
        .sender()
        .send(Event::Key(codeless_keymap::parse("j").unwrap()))
        .unwrap();
    let line = status(&mut fixture.view);
    assert!(!line.contains("3 matches"), "status line: {line:?}");
}
