//! Escape from a search, and one more typed character, after change
//! marks arrived while the search prompt was open (search-return-place,
//! release 2): the mark column takes two cells from the text, so the
//! document is laid out again with other wrapping. The cursor then goes
//! back to the text the search began at, on its row of the screen; and a
//! character typed goes on as if the marks had been there before the
//! prompt was opened. The other new layouts are in
//! `search_return_place.rs`.
//!
//! The marks come after the option `git.marks` is turned on while the
//! prompt is open, so that they cannot arrive before the prompt (the
//! job starts in the turn after the option is set).

#![cfg(unix)]

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use git_support::Repo;
use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 30,
    height: 12,
};
const TIMEOUT: Duration = Duration::from_secs(20);

/// The cursor's character: the last of a 57-character line, on its
/// second row at 30 columns and on its third at 28 (the mark column
/// takes two).
const COL: usize = 57;
const START: (usize, usize) = (3, COL);

/// Three long lines (the cursor is on the third), `plain 4` to `plain
/// 40`, `zebra target` and four more plain lines.
fn text() -> String {
    let mut text = String::new();
    for n in 1..=3 {
        text.push_str(&format!(
            "L{n} aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk\n"
        ));
    }
    for n in 4..=40 {
        text.push_str(&format!("plain {n}\n"));
    }
    text.push_str("zebra target\n");
    for n in 42..=45 {
        text.push_str(&format!("plain {n}\n"));
    }
    text
}

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// What the reader sees: where the cursor stands, the cell it is drawn
/// in, the rows of the screen (not the status row) and the top.
#[derive(Debug, PartialEq)]
struct Seen {
    at: (usize, usize),
    cell: Option<(u16, u16)>,
    rows: Vec<String>,
    top: u64,
}

struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
    _repo: Repo,
}

impl Viewer {
    fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params.clone())
            .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
    }

    fn keys(&mut self, keys: &str) {
        self.ok("keys.feed", json!({ "keys": keys }));
    }

    fn type_in(&mut self, text: &str) {
        self.ok("prompt.edit", json!({ "action": "insert", "text": text }));
    }

    /// A git command run to its end.
    fn git(&mut self, method: &str) {
        let handle = self.ok(method, json!({}));
        let job = handle["job"].as_str().unwrap().to_owned();
        let give_up = Instant::now() + TIMEOUT;
        loop {
            let status = self.ok("job.status", json!({ "job": job }));
            if status["state"] != "running" {
                assert_eq!(status["state"], "done", "{method}: {status}");
                return;
            }
            assert!(Instant::now() < give_up, "{method} did not end: {status}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Turns the loop until the `git.marks` job for the document at its
    /// revision is done.
    fn wait_marks(&mut self, path: &str) {
        let revision = self.ok("doc.info", json!({ "path": path }))["revision"].clone();
        let give_up = Instant::now() + TIMEOUT;
        loop {
            self.ok("job.list", json!({}));
            let found = self.finished.try_iter().any(|event| {
                let data = event.data;
                data["command"] == "git.marks"
                    && data["state"] == "done"
                    && data["result"]["path"] == path
                    && data["result"]["revision"] == revision
            });
            if found {
                // One more command: the marks are taken at a dispatch.
                self.ok("job.list", json!({}));
                return;
            }
            assert!(
                Instant::now() < give_up,
                "no git.marks for {path} at revision {revision}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn here(&mut self) -> (usize, usize) {
        let at = self.ok("view.cursor", json!({}));
        (
            usize::try_from(at["line"].as_u64().unwrap()).unwrap(),
            usize::try_from(at["col"].as_u64().unwrap()).unwrap(),
        )
    }

    fn seen(&mut self) -> Seen {
        let at = self.here();
        let mut rows: Vec<String> =
            serde_json::from_value(self.ok("view.render", json!({}))["lines"].clone()).unwrap();
        // Not the status row: it names the temporary directory.
        rows.pop();
        let top = self.ok("view.info", json!({}))["top"].as_u64().unwrap();
        let front = self.view.front_end();
        let cell = (1..SIZE.height - 1)
            .flat_map(|y| (0..SIZE.width).map(move |x| (x + 1, y + 1)))
            .find(|&(x, y)| front.style_at(x - 1, y - 1).is_some_and(|s| s.reverse));
        Seen {
            at,
            cell,
            rows,
            top,
        }
    }
}

/// A viewer on a file of a repository whose work tree has a changed
/// line, git asked about, the option `git.marks` off (so no marks yet),
/// and the cursor on [`START`].
fn fixture(name: &str) -> (Viewer, String) {
    let mut repo = Repo::new(name);
    repo.write(
        "f.txt",
        text().replace("plain 20\n", "plain twenty\n").as_bytes(),
    );
    repo.commit("Add the file");
    repo.write("f.txt", text().as_bytes());
    let file = repo.path("f.txt");
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let finished = session.registry().bus().subscribe("git.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(&file, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    let mut viewer = Viewer {
        view,
        finished,
        _repo: repo,
    };
    viewer.ok("config.set", json!({ "name": "git.marks", "value": false }));
    viewer.git("git.status");
    viewer.ok("doc.open", json!({ "path": file }));
    let at = viewer.ok("view.cursor", json!({ "line": START.0, "col": START.1 }));
    assert_eq!(
        (at["line"].as_u64(), at["col"].as_u64()),
        (Some(3), Some(57))
    );
    (viewer, file)
}

fn marks_on(viewer: &mut Viewer, file: &str) {
    viewer.ok("config.set", json!({ "name": "git.marks", "value": true }));
    viewer.wait_marks(file);
}

/// The control: the marks arrive with no prompt. The mark column is
/// there, the wrapping changed and the cursor is on the same text, on
/// the same row of the screen.
fn control(name: &str) -> Seen {
    let (mut viewer, file) = fixture(name);
    let before = viewer.seen();
    marks_on(&mut viewer, &file);
    let after = viewer.seen();
    assert_eq!(after.at, START, "the cursor's text is kept: {after:?}");
    assert!(
        after.rows.iter().any(|row| row.starts_with("  L3 ")),
        "the mark column is drawn: {:#?}",
        after.rows
    );
    assert_ne!(
        after.top, before.top,
        "the layout rows above the cursor changed"
    );
    assert_eq!(
        after.cell.expect("the cursor is on the screen").1,
        before.cell.expect("the cursor is on the screen").1,
        "the layout keeps the cursor's row of the screen"
    );
    after
}

fn escape(name: &str, typed: &str) {
    let wanted = control(&format!("{name}-control"));
    let (mut viewer, file) = fixture(name);
    let before = viewer.seen();
    viewer.keys("/");
    viewer.type_in(typed);
    marks_on(&mut viewer, &file);
    viewer.keys("esc");
    let after = viewer.seen();
    assert_eq!(after.at, wanted.at, "the text the search began at");
    assert_eq!(after.cell, wanted.cell, "the cell of the cursor");
    assert_eq!(after.top, wanted.top, "the top");
    assert_eq!(after.rows, wanted.rows, "the screen");
    assert_eq!(
        after.cell.map(|cell| cell.1),
        before.cell.map(|cell| cell.1),
        "the same row of the screen as before the prompt"
    );
}

fn typed(name: &str, prefix: &str, rest: &str) {
    let wanted = {
        let (mut viewer, file) = fixture(&format!("{name}-control"));
        marks_on(&mut viewer, &file);
        let shown = viewer.seen();
        viewer.keys("/");
        viewer.type_in(&format!("{prefix}{rest}"));
        let wanted = viewer.seen();
        assert_ne!(wanted.top, shown.top, "the fixture: the match scrolls");
        wanted
    };
    let (mut viewer, file) = fixture(name);
    viewer.keys("/");
    viewer.type_in(prefix);
    marks_on(&mut viewer, &file);
    viewer.type_in(rest);
    let after = viewer.seen();
    assert_eq!(after.at, wanted.at, "the cursor, as if laid out first");
    assert_eq!(after.top, wanted.top, "the top");
    assert_eq!(after.cell, wanted.cell, "the cell of the cursor");
    assert_eq!(after.rows, wanted.rows, "the screen");
}

#[test]
fn escape_after_change_marks_arrived_goes_back_to_the_text_and_its_row() {
    escape("srp-marks-escape", "zebra");
}

#[test]
fn escape_after_change_marks_arrived_with_nothing_found_goes_back_too() {
    escape("srp-marks-escape-none", "qqqq");
}

#[test]
fn a_character_typed_after_change_marks_arrived_goes_on_from_the_text_it_began_at() {
    typed("srp-marks-typed", "zebr", "a");
}

#[test]
fn a_nearer_match_typed_after_change_marks_arrived_goes_on_from_the_text_it_began_at() {
    typed("srp-marks-typed-near", "plain 1", "2");
}
