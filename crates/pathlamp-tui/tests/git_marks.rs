//! Change marks in the gutter of a file's normal view (gutter-marks),
//! seen through `view.render` on the virtual client, over fixture
//! repositories built with the real `git` (the core tests'
//! `git_support`, [`Repo`]).
//!
//! What every test expects (the story's "Adjusted 2026-12-07" and its
//! criteria 5 and 6):
//!
//! * The marks are the result of the core's `git.marks` job for the
//!   document's revision, taken from its `git.finished` event; the
//!   tests wait for that event before they look. Marks start only in a
//!   repository the reader asked git about, so each test runs
//!   `git.status` there first and then shows the file again.
//! * The mark column is one cell: `+` added, `~` changed, `-` removed,
//!   blank on a line with no mark and on a continuation row of a wrapped
//!   line. With line numbers off, the cell and a space come before the
//!   text; with them on, the cell comes right before the numbers'
//!   gutter (digits right-aligned, a space).
//! * A document with no marks for its revision has no column: a file
//!   whose new revision's job has not finished, a blame, diff or results
//!   document, any document with the option `git.marks` off.
//! * In a markdown document a row is marked by the source lines that
//!   begin on it, `changed` beating `added` beating `removed`.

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
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// `f.txt` as committed.
const COMMITTED: &str = "alpha\nbravo\ncharlie\ndelta\necho\n";

/// `f.txt` in the work tree: line 2 changed.
const CHANGED: &str = "alpha\nBRAVO\ncharlie\ndelta\necho\n";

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

/// A viewer of `size` on `path`, after the first frame, with a
/// subscription to `git.finished`.
struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
    size: Size,
}

impl Viewer {
    fn new(path: &str, size: Size) -> Viewer {
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        session.set_cache_dir(None);
        let finished = session.registry().bus().subscribe("git.finished");
        let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
        // The tests reload by command; the watcher's own reload of the
        // same write would make another revision whose marks are still to
        // come (marks-behind-help-test-race).
        view.session_mut().set_change_poster(|_| {});
        view.open(path, Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        Viewer {
            view,
            finished,
            size,
        }
    }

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

    /// `view.render`'s rows.
    fn screen(&mut self) -> Vec<String> {
        serde_json::from_value(self.ok("view.render", json!({}))["lines"].clone()).unwrap()
    }

    /// The rows of the frame as it is now, without turning the loop: no
    /// job is collected.
    fn frame(&mut self) -> Vec<String> {
        let screen = render_screen(self.view.view_mut(), self.size);
        let area = screen.buffer.area;
        (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| screen.buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    /// A git command run to its end; its job's status.
    fn git(&mut self, method: &str, params: Value) -> Value {
        let handle = self.ok(method, params);
        let job = handle["job"].as_str().unwrap().to_owned();
        let give_up = Instant::now() + TIMEOUT;
        loop {
            let status = self.ok("job.status", json!({ "job": job }));
            if status["state"] != "running" {
                assert_eq!(status["state"], "done", "{method}: {status}");
                return status;
            }
            assert!(Instant::now() < give_up, "{method} did not end: {status}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Turns the loop until `git.finished` says a `git.marks` job for
    /// `path` at the revision the document has now is done; its result.
    fn wait_marks(&mut self, path: &str) -> Value {
        let revision = self.ok("doc.info", json!({ "path": path }))["revision"].clone();
        let give_up = Instant::now() + TIMEOUT;
        loop {
            self.ok("job.list", json!({}));
            let found = self.finished.try_iter().map(|e| e.data).find(|data| {
                data["command"] == "git.marks"
                    && data["state"] == "done"
                    && data["result"]["path"] == path
                    && data["result"]["revision"] == revision
            });
            if let Some(data) = found {
                return data["result"].clone();
            }
            assert!(
                Instant::now() < give_up,
                "no git.marks for {path} at revision {revision}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// `git.status` from the current document, then `path` shown again,
    /// and its marks waited for.
    fn ask_and_show(&mut self, path: &str) -> Value {
        self.git("git.status", json!({}));
        self.ok("doc.open", json!({ "path": path }));
        self.wait_marks(path)
    }
}

/// A repository with `f.txt` committed as `committed` and changed to
/// `changed` in the work tree.
fn repo_with(name: &str, file: &str, committed: &str, changed: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write(file, committed.as_bytes());
    repo.commit("Add the file");
    repo.write(file, changed.as_bytes());
    repo
}

fn has(rows: &[String], row: &str) -> bool {
    rows.iter().any(|r| r == row)
}

/// The rows that start with a mark and a space.
fn marked(rows: &[String]) -> Vec<&String> {
    rows.iter()
        .filter(|r| ["+ ", "~ ", "- "].iter().any(|m| r.starts_with(m)))
        .collect()
}

// Criterion 6: `~` in the mark column of the changed line, a blank
// elsewhere; with line numbers, the column before the numbers; no column
// on a blame, diff or results document, nor with the option off.

#[test]
fn a_changed_line_has_a_tilde_in_the_mark_column_and_every_other_line_a_blank() {
    let repo = repo_with("tui-marks-tilde", "f.txt", COMMITTED, CHANGED);
    let file = repo.path("f.txt");
    let mut viewer = Viewer::new(&file, SIZE);
    let result = viewer.ask_and_show(&file);
    assert_eq!(
        result["marks"],
        json!([{"start": 2, "end": 2, "kind": "changed"}])
    );
    let rows = viewer.screen();
    for row in ["  alpha", "~ BRAVO", "  charlie", "  delta", "  echo"] {
        assert!(has(&rows, row), "{row:?} in {rows:#?}");
    }
    assert!(
        !has(&rows, "alpha"),
        "the text is after the column: {rows:#?}"
    );
    assert_eq!(marked(&rows), ["~ BRAVO"], "{rows:#?}");
}

#[test]
fn with_line_numbers_the_mark_column_is_before_the_numbers() {
    let committed: String = (1..=12).map(|i| format!("a{i:02}\n")).collect();
    let changed = committed.replace("a02\n", "A02\n");
    let repo = repo_with("tui-marks-numbers", "f.txt", &committed, &changed);
    let file = repo.path("f.txt");
    let mut viewer = Viewer::new(&file, SIZE);
    viewer.ask_and_show(&file);
    viewer.ok(
        "config.set",
        json!({"name": "view.line_numbers", "value": true}),
    );
    let rows = viewer.screen();
    for row in ["  1 a01", "~ 2 A02", "  3 a03", " 10 a10", " 12 a12"] {
        assert!(has(&rows, row), "{row:?} in {rows:#?}");
    }
}

#[test]
fn a_continuation_row_of_a_wrapped_marked_line_has_a_blank_mark() {
    // 35 characters with no space: 18 on the first row of the 18
    // columns the text has beside the mark column, 17 on the next (the
    // source wrap cuts at the width).
    let long = format!("BRAVO{}", "x".repeat(30));
    let changed = format!("alpha\n{long}\ncharlie\n");
    let repo = repo_with(
        "tui-marks-wrap",
        "f.txt",
        "alpha\nbravo\ncharlie\n",
        &changed,
    );
    let file = repo.path("f.txt");
    let narrow = Size {
        width: 20,
        height: 12,
    };
    let mut viewer = Viewer::new(&file, narrow);
    viewer.ask_and_show(&file);
    let rows = viewer.screen();
    let first = format!("~ {}", &long[..18]);
    let next = format!("  {}", &long[18..]);
    let at = rows
        .iter()
        .position(|r| *r == first)
        .unwrap_or_else(|| panic!("{first:?} in {rows:#?}"));
    assert_eq!(rows[at + 1], next, "{rows:#?}");
    assert!(has(&rows, "  alpha"), "{rows:#?}");
    assert!(has(&rows, "  charlie"), "{rows:#?}");
}

#[test]
fn a_diff_blame_or_results_document_has_no_mark_column() {
    let repo = repo_with("tui-marks-generated", "f.txt", COMMITTED, CHANGED);
    let file = repo.path("f.txt");
    let mut viewer = Viewer::new(&file, SIZE);
    viewer.ask_and_show(&file);
    assert!(has(&viewer.screen(), "~ BRAVO"));

    viewer.git("git.status", json!({}));
    let rows = viewer.screen();
    assert_eq!(
        viewer.ok("doc.info", json!({}))["path"],
        "results:git.status"
    );
    assert!(
        has(&rows, " M f.txt"),
        "the results line at the left edge: {rows:#?}"
    );

    viewer.git("git.diff", json!({ "path": file }));
    let rows = viewer.screen();
    assert!(
        has(&rows, "diff --git a/f.txt b/f.txt"),
        "the diff at the left edge: {rows:#?}"
    );
    assert!(has(&rows, "+BRAVO"), "{rows:#?}");

    viewer.git("git.blame", json!({ "path": file }));
    let rows = viewer.screen();
    let head = &repo.head()[..8];
    assert!(
        rows.iter().any(|r| r.starts_with(head)),
        "the blame at the left edge: {rows:#?}"
    );
    assert!(marked(&rows).is_empty(), "{rows:#?}");

    viewer.ok("doc.open", json!({ "path": file }));
    assert!(has(&viewer.screen(), "~ BRAVO"), "the file keeps its marks");
}

#[test]
fn the_option_off_draws_no_column() {
    let repo = repo_with("tui-marks-off", "f.txt", COMMITTED, CHANGED);
    let file = repo.path("f.txt");
    let mut viewer = Viewer::new(&file, SIZE);
    viewer.ask_and_show(&file);
    assert!(has(&viewer.screen(), "~ BRAVO"));
    viewer.ok("config.set", json!({"name": "git.marks", "value": false}));
    let rows = viewer.screen();
    for row in ["alpha", "BRAVO", "charlie"] {
        assert!(has(&rows, row), "{row:?} in {rows:#?}");
    }
    assert!(marked(&rows).is_empty(), "{rows:#?}");
}

// Question 10's answer: marks in markdown too, a row marked by the
// source lines that begin on it, the strongest kind winning.

#[test]
fn a_markdown_row_is_marked_by_the_strongest_kind_of_the_lines_that_begin_on_it() {
    let committed = "# Notes\n\none\ntwo\n\nthree\nfour\nfive\n\nsix\n";
    // `two` changed and `two more` added after it: one row, `changed`
    // and `added`. `THREE` added and `four` removed (marked on `five`,
    // the line that follows it): one row, `added` and `removed`.
    let changed = "# Notes\n\none\nTWO\ntwo more\n\nTHREE\nthree\nfive\n\nsix\n";
    let repo = repo_with("tui-marks-markdown", "notes.md", committed, changed);
    let file = repo.path("notes.md");
    let mut viewer = Viewer::new(&file, SIZE);
    let result = viewer.ask_and_show(&file);
    assert_eq!(
        result["marks"],
        json!([
            {"start": 4, "end": 4, "kind": "changed"},
            {"start": 5, "end": 5, "kind": "added"},
            {"start": 7, "end": 7, "kind": "added"},
            {"start": 9, "end": 9, "kind": "removed"},
        ]),
        "{result}"
    );
    let rows = viewer.screen();
    assert!(has(&rows, "~ one TWO two more"), "{rows:#?}");
    assert!(has(&rows, "+ THREE three five"), "{rows:#?}");
    assert!(has(&rows, "  six"), "{rows:#?}");
}

// Criterion 5, the tui's half: after an edit on disk and `doc.reload`,
// the new revision's marks are drawn, never the old revision's.

#[test]
fn after_a_reload_the_old_revision_s_marks_are_never_drawn() {
    let repo = repo_with("tui-marks-reload", "f.txt", COMMITTED, CHANGED);
    let file = repo.path("f.txt");
    let mut viewer = Viewer::new(&file, SIZE);
    viewer.ask_and_show(&file);
    assert!(has(&viewer.screen(), "~ BRAVO"));

    repo.write("f.txt", b"alpha\nbravo\ncharlie\nDELTA\necho\n");
    viewer.ok("doc.reload", json!({ "path": file }));
    // Before the new revision's job is collected: the old marks would
    // put `~` on line 2.
    let rows = viewer.frame();
    assert!(
        rows.iter().any(|r| r.ends_with("bravo")),
        "the new revision is shown: {rows:#?}"
    );
    assert!(
        marked(&rows).iter().all(|r| *r == "~ DELTA"),
        "no mark of the old revision: {rows:#?}"
    );

    viewer.wait_marks(&file);
    let rows = viewer.screen();
    assert!(has(&rows, "~ DELTA"), "{rows:#?}");
    assert!(has(&rows, "  bravo"), "{rows:#?}");
    assert_eq!(marked(&rows), ["~ DELTA"], "{rows:#?}");
}
