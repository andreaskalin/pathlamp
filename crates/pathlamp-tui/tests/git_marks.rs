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

// A record of several source lines: the mark of a line is on the row that
// shows its start.

/// A record whose quoted field has the lines `L00` to `L11` and `end`, each
/// begun by a word of its own.
fn record_text(lines: &[String]) -> String {
    format!("k,wide\na,first\nb,\"{}\"\nz,last\n", lines.join("\n"))
}

fn record_lines() -> Vec<String> {
    let line = |i| format!("L{i:02} aaaa bbbb cccc dddd");
    (0..12).map(line).chain(["end".to_owned()]).collect()
}

/// The record with `L00`, `L04` and the last line changed, `NEW` added after
/// `L02` and `L08` removed (marked on `L09`): the word each mark is for.
fn changed_record() -> (String, [(&'static str, char); 5]) {
    let mut lines = record_lines();
    lines[0] = lines[0].replace("aaaa", "AAAA");
    lines[4] = lines[4].replace("aaaa", "AAAA");
    lines[12] = "END".to_owned();
    lines.remove(8);
    lines.insert(3, "NEW aaaa bbbb cccc dddd".to_owned());
    let marks = [
        ("L00", '~'),
        ("NEW", '+'),
        ("L04", '~'),
        ("L09", '-'),
        ("END", '~'),
    ];
    (record_text(&lines), marks)
}

/// Each row with a word of `marks` has its mark, every other row a blank.
/// The words seen.
#[track_caller]
fn assert_marked_by_word(rows: &[String], marks: &[(&str, char)]) -> usize {
    // The status line and the breadcrumbs are no rows of the document.
    let document = &rows[1..rows.len() - 1];
    let mut seen = 0;
    for row in document {
        let here: Vec<_> = marks
            .iter()
            .filter(|(word, _)| row.contains(word))
            .collect();
        seen += here.len();
        // Of a row with two, the strongest: changed, added, removed.
        let strongest = ['~', '+', '-']
            .into_iter()
            .find(|kind| here.iter().any(|(_, k)| k == kind))
            .unwrap_or(' ');
        assert_eq!(
            row.chars().next().unwrap_or(' '),
            strongest,
            "{row:?} in {rows:#?}"
        );
    }
    seen
}

fn record_viewer(name: &str, size: Size) -> (Repo, Viewer, [(&'static str, char); 5]) {
    let (changed, marks) = changed_record();
    let repo = repo_with(name, "f.csv", &record_text(&record_lines()), &changed);
    let file = repo.path("f.csv");
    let mut viewer = Viewer::new(&file, size);
    viewer.ask_and_show(&file);
    (repo, viewer, marks)
}

const TALL: Size = Size {
    width: 30,
    height: 40,
};

#[test]
fn the_marks_of_a_wrapped_record_are_on_the_rows_that_show_their_lines() {
    let (_repo, mut viewer, marks) = record_viewer("tui-marks-record-wrap", TALL);
    viewer.ok("view.wrap", json!({"enabled": true}));
    for width in [30, 44, 23, 70] {
        viewer.ok("view.resize", json!({"width": width, "height": 40}));
        let rows = viewer.screen();
        assert_eq!(assert_marked_by_word(&rows, &marks), 5, "{rows:#?}");
    }
}

#[test]
fn a_record_partly_above_the_screen_has_its_marks_on_the_same_rows() {
    let size = Size {
        width: 30,
        height: 8,
    };
    let (_repo, mut viewer, marks) = record_viewer("tui-marks-record-above", size);
    viewer.ok("view.wrap", json!({"enabled": true}));
    let mut seen = std::collections::BTreeSet::<(&str, char)>::new();
    for _ in 0..30 {
        let rows = viewer.screen();
        assert_marked_by_word(&rows, &marks);
        seen.extend(
            marks
                .iter()
                .filter(|(word, _)| rows.iter().any(|r| r.contains(word))),
        );
        viewer.ok("view.scroll", json!({"unit": "line", "count": 1}));
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
}

#[test]
fn going_to_a_changed_line_of_a_record_goes_to_the_row_with_the_mark() {
    let (_repo, mut viewer, marks) = record_viewer("tui-marks-record-goto", TALL);
    viewer.ok("view.wrap", json!({"enabled": true}));
    let (changed, _) = changed_record();
    let line_of = |word: &str| {
        let at = changed.find(word).unwrap();
        changed[..at].matches('\n').count() + 1
    };
    let forwards: Vec<_> = marks.to_vec();
    let backwards: Vec<_> = marks.iter().rev().copied().collect();
    for (word, kind) in forwards.into_iter().chain(backwards) {
        viewer.ok(
            "view.goto",
            json!({"target": "line", "value": line_of(word)}),
        );
        let index = viewer.ok("view.cursor", json!({}))["index"]
            .as_u64()
            .unwrap();
        let top = viewer.ok("view.info", json!({}))["top"].as_u64().unwrap();
        let rows = viewer.screen();
        let row = &rows[usize::try_from(index - top).unwrap() + 1];
        assert!(row.contains(word), "{word}: {row:?} in {rows:#?}");
        assert!(row.starts_with(kind), "{word}: {row:?} in {rows:#?}");
    }
}

#[test]
fn a_record_that_is_not_wrapped_has_the_strongest_of_its_marks() {
    let (_repo, mut viewer, _) = record_viewer("tui-marks-record-chopped", TALL);
    let rows = viewer.screen();
    assert_eq!(marked(&rows).len(), 1, "{rows:#?}");
    assert!(marked(&rows)[0].starts_with("~  b "), "{rows:#?}");
}

// The header row and the ends of a table.

/// The marked rows of `file` as `changed`, committed as `committed`.
fn marked_table(name: &str, file: &str, committed: &str, changed: &str) -> Vec<String> {
    let repo = repo_with(name, file, committed, changed);
    let path = repo.path(file);
    let mut viewer = Viewer::new(&path, SIZE);
    viewer.ask_and_show(&path);
    let rows = viewer.screen();
    marked(&rows)
        .iter()
        .map(|row| row.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

const TABLE: &str = "key,value\nann,one\nbob,two\ncid,three\n";

#[test]
fn a_changed_header_row_of_a_table_has_its_mark() {
    let changed = TABLE.replace("value", "worth");
    let rows = marked_table("tui-marks-table-header", "t.csv", TABLE, &changed);
    assert_eq!(rows, ["~ key │ worth"]);
}

#[test]
fn a_tsv_table_has_its_mark() {
    let committed = TABLE.replace(',', "\t");
    let changed = committed.replace("two", "TWO");
    let rows = marked_table("tui-marks-table-tsv", "t.tsv", &committed, &changed);
    assert_eq!(rows, ["~ bob │ TWO"]);
}

#[test]
fn a_deleted_first_record_marks_the_row_after_it() {
    let changed = TABLE.replace("ann,one\n", "");
    let rows = marked_table("tui-marks-table-first", "t.csv", TABLE, &changed);
    assert_eq!(rows, ["- bob │ two"]);
}

#[test]
fn a_deleted_last_record_marks_the_last_row() {
    let changed = TABLE.replace("cid,three\n", "");
    let rows = marked_table("tui-marks-table-last", "t.csv", TABLE, &changed);
    assert_eq!(rows, ["- bob │ two"]);
}

// A record whose cells are all empty is on its own line, and an empty line
// between records is marked on the row after it.

/// The marked rows of the screen, each as its number and its mark. The
/// header of a table that is not wrapped is row 1, the divider row 2 and
/// the rows under it from 3 on.
fn marked_at(rows: &[String]) -> Vec<(usize, char)> {
    // The status line is no row of the document.
    (1..rows.len() - 1)
        .filter_map(|i| {
            let mark = rows[i].chars().next()?;
            "+~-".contains(mark).then_some((i, mark))
        })
        .collect()
}

/// A file as committed, as changed, and the rows marked for it.
type Marked<'a> = (&'a str, &'a str, &'a [(usize, char)]);

/// The marked rows of each file as changed, against the ones expected.
#[track_caller]
fn assert_marks(name: &str, file: &str, cases: &[Marked]) {
    let wrong: Vec<_> = cases
        .iter()
        .enumerate()
        .filter_map(|(i, &(committed, changed, expected))| {
            let repo = repo_with(&format!("{name}-{i}"), file, committed, changed);
            let path = repo.path(file);
            let mut viewer = Viewer::new(&path, SIZE);
            viewer.ask_and_show(&path);
            let rows = viewer.screen();
            let found = marked_at(&rows);
            (found != expected)
                .then(|| format!("{changed:?}: {found:?}, not {expected:?}\n{rows:#?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_record_that_became_empty_is_marked_on_its_row() {
    let full = "h,i\na,b\nc,d\ne,f\ng,h\n";
    assert_marks(
        "tui-marks-emptied",
        "t.csv",
        &[
            (full, "h,i\n,\nc,d\ne,f\ng,h\n", &[(3, '~')]),
            (full, "h,i\na,b\n,\ne,f\ng,h\n", &[(4, '~')]),
            (full, "h,i\na,b\nc,d\ne,f\n,\n", &[(6, '~')]),
            (full, "h,i\na,b\n,\n,\ng,h\n", &[(4, '~'), (5, '~')]),
            (full, ",\na,b\nc,d\ne,f\ng,h\n", &[(1, '~')]),
            (full, "h,i\na,b\n\"\",\"\"\ne,f\ng,h\n", &[(4, '~')]),
            // No newline ends the file.
            ("h,i\na,b\nc,d", "h,i\na,b\n,", &[(4, '~')]),
            ("h,i\r\na,b\r\nc,d\r\n", "h,i\r\n,\r\nc,d\r\n", &[(3, '~')]),
        ],
    );
}

#[test]
fn an_added_empty_record_is_marked_on_its_row() {
    let full = "h,i\na,b\nc,d\n";
    assert_marks(
        "tui-marks-added-empty",
        "t.csv",
        &[
            (full, "h,i\n,\na,b\nc,d\n", &[(3, '+')]),
            (full, "h,i\na,b\n,\n,\nc,d\n", &[(4, '+'), (5, '+')]),
            (full, "h,i\na,b\nc,d\n,\n", &[(5, '+')]),
        ],
    );
}

#[test]
fn a_record_removed_before_an_empty_one_marks_the_empty_row() {
    let full = "h,i\na,b\nc,d\n,\ne,f\n";
    assert_marks(
        "tui-marks-removed-before-empty",
        "t.csv",
        &[(full, "h,i\na,b\n,\ne,f\n", &[(4, '-')])],
    );
}

#[test]
fn an_empty_row_of_a_markdown_table_has_its_mark() {
    let full = "| h | i |\n|---|---|\n| a | b |\n| c | d |\n| e | f |\n";
    let first = full.replace("| a | b |", "|   |   |");
    let last = full.replace("| e | f |", "|   |   |");
    let two = first.replace("| c | d |", "|   |   |");
    let header = full.replace("| h | i |", "|   |   |");
    let quoted = |text: &str| text.lines().map(|l| format!("> {l}\n")).collect::<String>();
    assert_marks(
        "tui-marks-empty-markdown",
        "t.md",
        &[
            (full, &first, &[(3, '~')]),
            (full, &last, &[(5, '~')]),
            (full, &two, &[(3, '~'), (4, '~')]),
            (full, &header, &[(1, '~')]),
            (&quoted(full), &quoted(&two), &[(3, '~'), (4, '~')]),
        ],
    );
}

/// Its text begins behind a `|`, a `,` or a quote, and the line does not.
#[test]
fn a_changed_first_row_is_marked_and_not_the_rule_above_it() {
    let table = "| h | i |\n|---|---|\n| a | b |\n| c | d |\n";
    let first = table.replace("| a |", "| x |");
    assert_marks(
        "tui-marks-first-markdown",
        "t.md",
        &[(table, &first, &[(3, '~')])],
    );
    let csv = "h,i\na,b\nc,d\n";
    assert_marks(
        "tui-marks-first-csv",
        "t.csv",
        &[
            (csv, "h,i\n,b\nc,d\n", &[(3, '~')]),
            (csv, "h,i\n\"x\",b\nc,d\n", &[(3, '~')]),
        ],
    );
}

#[test]
fn a_row_of_empty_cells_wider_than_the_window_has_its_mark() {
    let header = vec!["name"; 30].join(",");
    let full = vec!["v"; 30].join(",");
    let empty = ",".repeat(29);
    let committed = format!("{header}\n{full}\n{full}\n");
    let changed = format!("{header}\n{full}\n{empty}\n");
    let repo = repo_with("tui-marks-empty-wide", "t.csv", &committed, &changed);
    let path = repo.path("t.csv");
    let mut viewer = Viewer::new(&path, SIZE);
    viewer.ask_and_show(&path);
    for wrap in [false, true] {
        viewer.ok("view.wrap", json!({ "enabled": wrap }));
        let rows = viewer.screen();
        assert_eq!(marked_at(&rows), [(4, '~')], "wrap {wrap}: {rows:#?}");
    }
}

// An empty line between records has no row: its mark is on the row after it,
// on the last row at the end.

#[test]
fn an_added_empty_line_is_marked_on_the_row_after_it() {
    let full = "h,i\na,b\nc,d\n";
    assert_marks(
        "tui-marks-added-line",
        "t.csv",
        &[
            (full, "h,i\na,b\n\nc,d\n", &[(4, '+')]),
            (full, "h,i\n\na,b\nc,d\n", &[(3, '+')]),
            (full, "h,i\na,b\n\n\n\nc,d\n", &[(4, '+')]),
            // Above the first record.
            (full, "\nh,i\na,b\nc,d\n", &[(1, '+')]),
            // At the end, on the last row.
            (full, "h,i\na,b\nc,d\n\n", &[(4, '+')]),
            (full, "h,i\na,b\nc,d\n\n\n", &[(4, '+')]),
            (
                "h,i\r\na,b\r\nc,d\r\n",
                "h,i\r\na,b\r\n\r\nc,d\r\n",
                &[(4, '+')],
            ),
            // The row after is an empty record.
            ("h,i\na,b\n,\n", "h,i\na,b\n\n,\n", &[(4, '+')]),
            // Changed beats added.
            (full, "h,i\na,b\n\nc,D\n", &[(4, '~')]),
        ],
    );
}

#[test]
fn a_removed_empty_line_is_marked_on_the_row_after_it() {
    let two = "h,i\na,b\n\n\nc,d\n";
    assert_marks(
        "tui-marks-removed-line",
        "t.csv",
        &[
            // One of two: the line that follows the removal is empty.
            (two, "h,i\na,b\n\nc,d\n", &[(4, '-')]),
            // At the end, on the last row.
            ("h,i\na,b\nc,d\n\n\n", "h,i\na,b\nc,d\n\n", &[(4, '-')]),
            ("h,i\na,b\nc,d\n\n", "h,i\na,b\nc,d\n", &[(4, '-')]),
        ],
    );
}

/// The one empty line of a long table is above its row 256, 257 or 258:
/// where its second piece begins, and beside it.
#[test]
fn an_added_empty_line_is_marked_in_a_long_table() {
    let records: Vec<String> = (1..=600).map(|i| format!("r{i},v\n")).collect();
    let committed = format!("h,i\n{}", records.concat());
    for above in [255, 256, 257] {
        let mut changed = records.clone();
        changed.insert(above - 1, "\n".to_owned());
        let changed = format!("h,i\n{}", changed.concat());
        let name = format!("tui-marks-added-line-long-{above}");
        let repo = repo_with(&name, "t.csv", &committed, &changed);
        let path = repo.path("t.csv");
        let mut viewer = Viewer::new(&path, SIZE);
        viewer.ask_and_show(&path);
        // The line of record `above`, after the header and the empty line.
        viewer.ok("view.goto", json!({"target": "line", "value": above + 2}));
        let rows = viewer.screen();
        let found: Vec<_> = marked(&rows)
            .iter()
            .map(|row| row.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
            .collect();
        assert_eq!(found, [format!("+ r{above}")], "{rows:#?}");
    }
}
