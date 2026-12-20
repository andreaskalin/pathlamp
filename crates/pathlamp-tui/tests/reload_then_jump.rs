//! A reload followed by a jump shows the target as the jump alone does
//! (release 2, reload-place-regressions): the view catches up once after
//! both, so it must not take the reload for a plain one and put the old
//! cursor's row and screen row on the new line.
//!
//! The jump alone is the reference: a second viewer on the changed text,
//! brought to the same place, which then does the jump and no reload.
//! The reference is what the jump gives (commit c2c480c2 has the
//! behaviour of a jump after the screen was kept over a reload); the
//! tests only ask that a reload before it changes nothing.
//!
//! Nothing waits for a clock. The change is delivered to the change
//! feed through a fake tree watcher, as its thread would, and the loop
//! is turned once: the feed reloads the open file (the file watcher
//! fails, so the change is not held for the file watcher's own reload)
//! and `user.follow` jumps, in one turn, which is one catch-up of the
//! view. The commands' path sends `doc.reload` and `nav.goto` as one
//! batch, which is one catch-up too.
//!
//! The viewer is 60 columns by 16 rows.

mod mouse_common;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use mouse_common::*;
use pathlamp_core::{
    Change, ChangeKind, ChangeSink, FileWatcher, Session, TreeWatch, TreeWatcherFactory,
};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 60,
    height: 16,
};

/// The sink the feed handed the fake tree watcher.
type Sink = Arc<Mutex<Option<ChangeSink>>>;

struct FakeTree;

impl TreeWatch for FakeTree {
    fn is_scanning(&self) -> bool {
        false
    }

    fn unwatched(&self) -> Option<String> {
        None
    }
}

/// A file watcher that cannot watch: the open file is then not held for
/// its own reload, and the feed reloads it itself.
struct NoWatch;

impl FileWatcher for NoWatch {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Err(io::Error::other("not watched in this test"))
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// Thirty lines that each wrap to about six rows.
fn text() -> String {
    (1..=30)
        .map(|n| {
            format!(
                "line-{n} {}\n",
                (0..80).map(|w| format!("w{w} ")).collect::<String>()
            )
        })
        .collect()
}

/// `text` with the start of line `line` changed.
fn changed(line: usize) -> String {
    text().replace(&format!("line-{line} "), &format!("LINE-{line} changed "))
}

struct Scenario {
    wrapped: bool,
    /// The cursor is on a row of its line below the first (a wrapped
    /// line); otherwise on the first.
    continuation: bool,
    /// The line the cursor is on before the change.
    from: u64,
    /// The line the jump goes to, and the line that changed.
    to: usize,
}

fn body_of(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

struct Viewer {
    view: EventLoop,
    sink: Sink,
    path: PathBuf,
    _dir: TempDir,
}

/// A viewer on `text` in a project of its own, brought to the place the
/// scenario starts from, following if `follow`.
fn viewer(text: &str, scenario: &Scenario, follow: bool) -> Viewer {
    let (dir, path) = file("notes.txt", text);
    // The session knows the file by its real path (the temporary
    // directory may be a symlink, as on macOS), and so must the watcher.
    let path = path.canonicalize().unwrap();
    std::fs::create_dir_all(dir.path().join(".git")).unwrap();
    let sink: Sink = Arc::default();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    session.set_watcher_factory(Box::new(|_| Ok(Box::new(NoWatch))));
    let keep = Arc::clone(&sink);
    let factory: TreeWatcherFactory = Box::new(move |_: &Path, new: ChangeSink| {
        *keep.lock().unwrap() = Some(new);
        Ok(Box::new(FakeTree) as Box<dyn TreeWatch>)
    });
    session.set_tree_watcher_factory(factory);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    if !scenario.wrapped {
        ok(&mut view, "view.wrap", json!({"enabled": false}));
    }
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": scenario.from}),
    );
    // The cursor on the first row of its line, the top in the middle of
    // the line above; or, when the line wraps, further down the line.
    let first = ok(&mut view, "view.cursor", json!({"line": scenario.from}));
    assert_eq!(first["line"], json!(scenario.from), "{first}");
    if scenario.continuation {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": 4}),
        );
        let now = ok(&mut view, "view.cursor", json!({}));
        assert_eq!(now["line"], json!(scenario.from), "{now}");
        assert!(
            now["index"].as_u64() > first["index"].as_u64(),
            "the cursor is on a continuation row: {first} then {now}"
        );
    }
    let rows = body_of(&mut view);
    if scenario.wrapped {
        assert!(
            !rows[0].starts_with("line-"),
            "the top is inside a wrapped line: {rows:#?}"
        );
    }
    if follow {
        let started = ok(&mut view, "user.follow", json!({"state": "start"}));
        assert_eq!(started["following"], true, "{started}");
    }
    Viewer {
        view,
        sink,
        path,
        _dir: dir,
    }
}

impl Viewer {
    fn path(&self) -> &str {
        self.path.to_str().unwrap()
    }

    /// What the reader sees: the rows between the bar and the status
    /// line.
    fn body(&mut self) -> Vec<String> {
        body_of(&mut self.view)
    }

    /// The cursor's row of the layout and the top row.
    fn place(&mut self) -> (u64, u64) {
        let at = ok(&mut self.view, "view.cursor", json!({}));
        (at["index"].as_u64().unwrap(), top(&mut self.view))
    }

    fn jump(&mut self, line: usize) {
        let path = self.path().to_owned();
        ok(
            &mut self.view,
            "nav.goto",
            json!({"path": path, "line": line}),
        );
    }

    /// The file is rewritten, and the feed's watcher says so; one turn
    /// of the loop reloads and follows.
    fn followed_change(&mut self, text: &str) {
        std::fs::write(&self.path, text).unwrap();
        let sink = self.sink.lock().unwrap();
        (sink.as_ref().expect("following started the feed"))(vec![Change {
            path: self.path.clone(),
            kind: ChangeKind::Modified,
        }]);
        drop(sink);
        self.view.sender().send(Event::JobFinished).unwrap();
        self.view.turn().unwrap();
    }

    /// The file is rewritten, and a reload and a jump are one request.
    fn reload_and_jump(&mut self, text: &str, line: usize) {
        std::fs::write(&self.path, text).unwrap();
        let batch = json!([
            {"jsonrpc": "2.0", "id": 1, "method": "doc.reload", "params": {"path": self.path()}},
            {"jsonrpc": "2.0", "id": 2, "method": "nav.goto", "params": {"path": self.path(), "line": line}},
        ]);
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Line {
                line: batch.to_string(),
                reply,
            })
            .unwrap();
        self.view.turn().unwrap();
        let answered: Value = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
        for response in answered.as_array().unwrap() {
            assert!(response.get("error").is_none(), "{answered}");
        }
    }
}

/// The place and the screen of the jump alone, on the changed text, and
/// the premises that make the comparison mean something.
fn reference(scenario: &Scenario) -> (Vec<String>, (u64, u64)) {
    let mut alone = viewer(&changed(scenario.to), scenario, false);
    let before = (alone.body(), alone.place());
    alone.jump(scenario.to);
    let (body, place) = (alone.body(), alone.place());
    let marker = format!("LINE-{} changed", scenario.to);
    assert!(
        body.iter().any(|row| row.contains(&marker)),
        "the jump alone shows the start of the changed line: {body:#?}"
    );
    assert!(
        before.1 != place || before.0 != body || scenario.from as usize == scenario.to,
        "the jump alone moves something: {body:#?}"
    );
    (body, place)
}

fn same_as_the_jump_alone(scenario: &Scenario, shown: (Vec<String>, (u64, u64))) {
    let (body, place) = reference(scenario);
    assert_eq!(shown.1, place, "cursor and top");
    assert_eq!(shown.0, body, "screen");
}

fn by_follow(scenario: &Scenario) {
    let mut view = viewer(&text(), scenario, true);
    view.followed_change(&changed(scenario.to));
    let shown = (view.body(), view.place());
    same_as_the_jump_alone(scenario, shown);
}

fn by_commands(scenario: &Scenario) {
    let mut view = viewer(&text(), scenario, false);
    view.reload_and_jump(&changed(scenario.to), scenario.to);
    let shown = (view.body(), view.place());
    same_as_the_jump_alone(scenario, shown);
}

const WRAPPED: Scenario = Scenario {
    wrapped: true,
    continuation: false,
    from: 5,
    to: 20,
};

#[test]
fn a_followed_change_shows_the_line_as_the_jump_alone_does_wrapped() {
    by_follow(&WRAPPED);
}

#[test]
fn a_followed_change_shows_the_line_as_the_jump_alone_does_with_the_cursor_on_a_continuation_row() {
    by_follow(&Scenario {
        continuation: true,
        ..WRAPPED
    });
}

#[test]
fn a_followed_change_shows_the_line_as_the_jump_alone_does_unwrapped() {
    by_follow(&Scenario {
        wrapped: false,
        ..WRAPPED
    });
}

#[test]
fn a_followed_change_of_the_cursors_own_line_shows_it_as_the_jump_alone_does() {
    by_follow(&Scenario {
        continuation: true,
        to: 5,
        ..WRAPPED
    });
}

#[test]
fn a_followed_change_of_the_cursors_own_line_shows_it_as_the_jump_alone_does_unwrapped() {
    by_follow(&Scenario {
        wrapped: false,
        to: 5,
        ..WRAPPED
    });
}

#[test]
fn a_reload_and_a_jump_in_one_request_show_the_line_as_the_jump_alone_does_wrapped() {
    by_commands(&WRAPPED);
}

#[test]
fn a_reload_and_a_jump_in_one_request_show_the_line_as_the_jump_alone_does_from_a_continuation_row()
{
    by_commands(&Scenario {
        continuation: true,
        ..WRAPPED
    });
}

#[test]
fn a_reload_and_a_jump_in_one_request_show_the_line_as_the_jump_alone_does_unwrapped() {
    by_commands(&Scenario {
        wrapped: false,
        ..WRAPPED
    });
}

#[test]
fn a_reload_and_a_jump_to_the_cursors_own_line_in_one_request_show_it_as_the_jump_alone_does() {
    by_commands(&Scenario {
        continuation: true,
        to: 5,
        ..WRAPPED
    });
}
