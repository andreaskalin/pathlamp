//! Laying the document out again keeps the place (release 2,
//! relayout-keeps-place): through the dispatcher, on viewers that watch
//! nothing.
//!
//! Five kinds of events lay a document out again after the reader has
//! settled on a place: change marks that arrive after a reload (a git
//! work tree), an option that changes the layout (`view.line_numbers`,
//! `view.join_lines`, `tabs.width`, `view.wrap`), the end of a
//! formatting job that follows a reload, a resize while that job runs,
//! and the first reload with the column cursor on a table's rule. None
//! of them may move the cursor off its text, nor the cursor's row on the
//! screen, nor the sideways scroll.
//!
//! How the tests compare:
//!
//! * "The same text" is the cursor's source line (`view.info` `cursor`)
//!   and, with the column cursor on, the offset of its character in the
//!   file (`view.cursor` `offset`). The cursor is put on a later row of a
//!   long wrapped line where the case says so, so that the first row of
//!   its line is not the same as its row.
//! * "The same row" is the cursor's row index minus the top row, the
//!   place on the screen. It is demanded only at places in the middle of
//!   a document, with the top far from row 0 and at least a screen of
//!   rows below the cursor, which the tests assert as premises: near
//!   either end the row cannot always be the same.
//! * The screens are compared as the rows between the breadcrumbs and
//!   the status line, which are left out. Marks are in a column of two
//!   cells (the mark and a space) at the left; a view that has them
//!   before a reload has them again after the job, so those two screens
//!   are compared whole, with the mark cell itself blanked. The view
//!   without them, in between, is compared only by text and row, as its
//!   rows wrap at another width.
//! * Nothing is waited for by time. The loop is turned, by commands,
//!   until the thing has happened, with a generous deadline.

#![cfg(unix)]

mod mouse_common;

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::io;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use git_support::Repo;
use mouse_common::*;
use pathlamp_core::command::Event as Published;
use pathlamp_core::{FileWatcher, Session};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The deadline of every wait: generous, as a loaded machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// The screen row (from 0, between the breadcrumbs and the status line)
/// the cursor is put on.
const ROW: i64 = 8;

/// The rows of the screen between the breadcrumbs and the status line.
fn body(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    rows[1..rows.len() - 1].to_vec()
}

/// The body with the cell of the mark column blanked, whatever it shows.
fn without_mark_cells(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let mut chars = row.chars();
            match chars.next() {
                Some('+' | '~' | '-') => format!(" {}", chars.as_str()),
                _ => row.clone(),
            }
        })
        .collect()
}

/// The rows that begin with a change mark and a space.
fn marked(rows: &[String]) -> Vec<&String> {
    rows.iter()
        .filter(|row| ["+ ", "~ ", "- "].iter().any(|mark| row.starts_with(mark)))
        .collect()
}

/// The first body row where two screens differ, in words; `None` when
/// they are the same.
fn first_difference(before: &[String], after: &[String]) -> Option<String> {
    (before != after).then(|| {
        let at = before
            .iter()
            .zip(after)
            .position(|(b, a)| b != a)
            .unwrap_or(before.len().min(after.len()));
        format!(
            "from body row {at}: {:?} -> {:?}",
            before.get(at),
            after.get(at)
        )
    })
}

/// Everything about the place that the tests compare.
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    /// The cursor's source line.
    line: u64,
    /// The file offset of the column cursor's character (the cursor
    /// line's start with the column cursor off).
    offset: u64,
    /// The row index of the cursor and of the top.
    index: i64,
    top: i64,
    hscroll: u64,
    body: Vec<String>,
}

impl Spot {
    /// The cursor's row on the screen.
    fn row(&self) -> i64 {
        self.index - self.top
    }

    /// The place in words, without the screen.
    fn words(&self) -> String {
        format!(
            "line {}, offset {}, row {} (index {}, top {}), hscroll {}",
            self.line,
            self.offset,
            self.row(),
            self.index,
            self.top,
            self.hscroll
        )
    }
}

fn spot(view: &mut EventLoop) -> Spot {
    let shown = info(view);
    let at = ok(view, "view.cursor", json!({}));
    let offset = match at["offset"].as_u64() {
        Some(offset) => offset,
        None => ok(view, "session.info", json!({}))["location"]["pos"]["offset"]
            .as_u64()
            .unwrap(),
    };
    Spot {
        line: shown["cursor"].as_u64().unwrap(),
        offset,
        index: at["index"].as_i64().unwrap(),
        top: shown["top"].as_i64().unwrap(),
        hscroll: shown["hscroll"].as_u64().unwrap(),
        body: body(view),
    }
}

/// The number of layout rows of the document at `path`, from a viewer of
/// its own that goes to the last row.
fn total_rows(path: &Path) -> i64 {
    let mut view = viewing_path(path, SIZE, false);
    ok(&mut view, "view.goto", json!({"target": "line"}));
    ok(&mut view, "view.cursor", json!({}))["index"]
        .as_i64()
        .unwrap()
        + 1
}

/// Puts the cursor on the screen row `ROW`, starting from line
/// `line`, and returns the line chosen: the first of the next eight that
/// gives the place `later` asks for (with the column cursor on: on a
/// later row of its source line, or on the first; `None`: any).
///
/// With the column cursor on, the cursor is walked `walk` rows down
/// from the top of the line, then a row at a time up or down to the row
/// asked for. With it off, the cursor keeps its row when the view
/// scrolls, so it is put on the second line from the one gone to, and
/// its row (4 to 12) is whatever that gives.
///
/// Asserts what the comparisons rely on: the cursor is on that row, the
/// top is far from row 0 and a screen of rows is left below the cursor.
fn settle(
    view: &mut EventLoop,
    path: &Path,
    line: u64,
    column: bool,
    walk: usize,
    later: Option<bool>,
) {
    for line in line..line + 8 {
        ok(view, "view.goto", json!({"target": "line", "value": line}));
        if column {
            ok(view, "view.column", json!({"enabled": true}));
            for _ in 0..walk {
                key(view, "j");
            }
            let mut presses = 0;
            while spot(view).row() < ROW && presses < 60 {
                key(view, "j");
                presses += 1;
            }
            while spot(view).row() > ROW && presses < 120 {
                key(view, "k");
                presses += 1;
            }
        } else {
            // The cursor keeps its row when the view scrolls, so it is
            // put on a line below the top and the row is what it is.
            ok(view, "view.cursor", json!({"line": line + 2}));
            if !(4..=12).contains(&spot(view).row()) {
                continue;
            }
        }
        let col = ok(view, "view.cursor", json!({}))["col"].as_u64();
        match (later, col) {
            (Some(want), Some(col)) if (col > 1) != want => {
                ok(view, "view.column", json!({"enabled": false}));
                continue;
            }
            _ => break,
        }
    }
    let now = spot(view);
    if column {
        assert_eq!(now.row(), ROW, "premise: the cursor's row: {}", now.words());
    } else {
        assert!(
            (4..=12).contains(&now.row()),
            "premise: the cursor's row is in the middle of the screen: {}",
            now.words()
        );
    }
    if let (Some(want), Some(col)) = (later, ok(view, "view.cursor", json!({}))["col"].as_u64()) {
        assert_eq!(
            col > 1,
            want,
            "premise: a later row of the line: {}",
            now.words()
        );
    }
    assert!(
        now.top >= 10,
        "premise: the top is far from row 0: {}",
        now.words()
    );
    let total = total_rows(path);
    let below = i64::from(SIZE.height) - 2 - ROW;
    assert!(
        total - now.index > below + 6,
        "premise: rows enough below the cursor: {total} rows, {}",
        now.words()
    );
}

// ---------------------------------------------------------------------
// Options that change the layout
// ---------------------------------------------------------------------

/// Long source lines with tabs, wrapped at 60 columns to four or five
/// rows each.
fn wrapped_text() -> String {
    (1..=60)
        .map(|n| format!("line-{n}\t{}\n", "word ".repeat(40 + n % 7)))
        .collect()
}

/// Lines of 14 tab-separated cells: their width depends on the tab
/// stops.
fn tabbed_text() -> String {
    (1..=100)
        .map(|n| format!("k{n}{}\n", "\tcell".repeat(14)))
        .collect()
}

/// Paragraphs of hard-wrapped lines of different lengths, so that a
/// source line starts in the middle of a row of the joined paragraph.
fn joined(paragraphs: usize) -> String {
    (1..=paragraphs)
        .map(|p| {
            (1..=6)
                .map(|l| format!("p{p}l{l} {}\n", "word ".repeat(4 + (l * 7 + p) % 23)))
                .collect::<String>()
                + "\n"
        })
        .collect()
}

/// A JSON array on one line, formatted by the view into rows of its own
/// (small, so the plan is made at once). Its strings are long, so that
/// rows wrap.
fn one_line_json() -> String {
    format!(
        "[{}]\n",
        (0..60)
            .map(|n| format!(
                "{{\"seq\":{n},\"event\":\"{}\",\"note\":\"{}\"}}",
                format!("e{n} ").repeat(30),
                "note ".repeat(12)
            ))
            .collect::<Vec<_>>()
            .join(",")
    )
}

/// One option change and where the cursor is when it comes.
struct OptionCase {
    file: &'static str,
    text: String,
    option: &'static str,
    changed: Value,
    /// The cursor's source line to start from, the column cursor, how
    /// many rows to walk down first, and with the column cursor on
    /// whether it ends up on a later row of its line (`Some(true)`) or
    /// on the first (`Some(false)`), a premise.
    line: u64,
    column: bool,
    walk: usize,
    later: Option<bool>,
    /// Whether the layout is expected to differ (a premise).
    layout_changes: bool,
}

/// Sets the option, then sets it back; the problems found, in words.
/// After the change the cursor is on its text and its row; after the
/// way back, everything is as it was, the screen included.
fn option_problems(case: &OptionCase) -> Vec<String> {
    let (_dir, path) = file(case.file, &case.text);
    let mut view = viewing_path(&path, SIZE, false);
    let original = ok(&mut view, "config.get", json!({"name": case.option}));
    assert_ne!(
        original, case.changed,
        "premise: the option has another value now"
    );
    settle(
        &mut view,
        &path,
        case.line,
        case.column,
        case.walk,
        case.later,
    );
    let before = spot(&mut view);
    if case.file.ends_with(".json") {
        assert_eq!(
            info(&mut view)["format"]["formatted"],
            json!(true),
            "premise: the JSON is shown formatted"
        );
    }
    let name = case.option;
    let mut problems = vec![];

    ok(
        &mut view,
        "config.set",
        json!({"name": name, "value": case.changed}),
    );
    let changed = spot(&mut view);
    if case.layout_changes && changed.body == before.body {
        panic!(
            "premise: {name}={} lays the document out differently",
            case.changed
        );
    }
    if changed.line != before.line || changed.offset != before.offset {
        problems.push(format!(
            "{name}={}: the cursor is on other text: {} -> {}",
            case.changed,
            before.words(),
            changed.words()
        ));
    }
    if changed.row() != before.row() {
        problems.push(format!(
            "{name}={}: the cursor's screen row {} -> {} ({} -> {})",
            case.changed,
            before.row(),
            changed.row(),
            before.words(),
            changed.words()
        ));
    }

    ok(
        &mut view,
        "config.set",
        json!({"name": name, "value": original}),
    );
    let back = spot(&mut view);
    if back != before {
        problems.push(format!(
            "{name}={} and back to {original}: {} -> {}{}",
            case.changed,
            before.words(),
            back.words(),
            first_difference(&before.body, &back.body)
                .map(|difference| format!("; the screen {difference}"))
                .unwrap_or_default()
        ));
    }
    problems
}

fn assert_option_keeps_place(case: &OptionCase) {
    let problems = option_problems(case);
    assert!(problems.is_empty(), "{:#?}", problems);
}

#[test]
fn line_numbers_keep_a_cursor_on_the_first_row_of_a_wrapped_line() {
    assert_option_keeps_place(&OptionCase {
        file: "wrapped.txt",
        text: wrapped_text(),
        option: "view.line_numbers",
        changed: json!(true),
        line: 12,
        column: false,
        walk: 0,
        later: None,
        layout_changes: true,
    });
}

#[test]
fn line_numbers_keep_a_cursor_on_a_later_row_of_a_wrapped_line() {
    assert_option_keeps_place(&OptionCase {
        file: "wrapped.txt",
        text: wrapped_text(),
        option: "view.line_numbers",
        changed: json!(true),
        line: 12,
        column: true,
        walk: 0,
        later: Some(true),
        layout_changes: true,
    });
}

#[test]
fn line_numbers_keep_a_cursor_in_source_code() {
    assert_option_keeps_place(&OptionCase {
        file: "wrapped.rs",
        text: wrapped_text(),
        option: "view.line_numbers",
        changed: json!(true),
        line: 12,
        column: true,
        walk: 0,
        later: Some(true),
        layout_changes: true,
    });
}

#[test]
fn line_numbers_keep_a_cursor_in_formatted_json() {
    assert_option_keeps_place(&OptionCase {
        file: "one.json",
        text: one_line_json(),
        option: "view.line_numbers",
        changed: json!(true),
        line: 1,
        column: true,
        walk: 40,
        later: None,
        layout_changes: true,
    });
}

#[test]
fn joining_lines_off_keeps_a_cursor_on_a_later_row_of_a_paragraph() {
    assert_option_keeps_place(&OptionCase {
        file: "joined.md",
        text: joined(30),
        option: "view.join_lines",
        changed: json!(false),
        line: 36,
        column: true,
        walk: 0,
        later: Some(true),
        layout_changes: true,
    });
}

#[test]
fn joining_lines_off_keeps_the_cursor_line_of_a_paragraph() {
    assert_option_keeps_place(&OptionCase {
        file: "joined.md",
        text: joined(30),
        option: "view.join_lines",
        changed: json!(false),
        line: 38,
        column: false,
        walk: 0,
        later: None,
        layout_changes: true,
    });
}

#[test]
fn joining_lines_off_keeps_a_cursor_in_formatted_json() {
    assert_option_keeps_place(&OptionCase {
        file: "one.json",
        text: one_line_json(),
        option: "view.join_lines",
        changed: json!(false),
        line: 1,
        column: true,
        walk: 40,
        later: None,
        layout_changes: false,
    });
}

#[test]
fn another_tab_width_keeps_a_cursor_on_a_later_row_of_a_wrapped_line() {
    assert_option_keeps_place(&OptionCase {
        file: "tabbed.txt",
        text: tabbed_text(),
        option: "tabs.width",
        changed: json!(2),
        line: 12,
        column: true,
        walk: 0,
        later: Some(true),
        layout_changes: true,
    });
}

#[test]
fn another_tab_width_keeps_a_cursor_in_source_code() {
    assert_option_keeps_place(&OptionCase {
        file: "tabbed.rs",
        text: tabbed_text(),
        option: "tabs.width",
        changed: json!(2),
        line: 12,
        column: false,
        walk: 0,
        later: None,
        layout_changes: true,
    });
}

#[test]
fn another_tab_width_keeps_a_cursor_in_formatted_json() {
    assert_option_keeps_place(&OptionCase {
        file: "one.json",
        text: one_line_json(),
        option: "tabs.width",
        changed: json!(2),
        line: 1,
        column: true,
        walk: 40,
        later: None,
        layout_changes: false,
    });
}

#[test]
fn not_wrapping_keeps_the_cursor_line_of_wrapped_text() {
    assert_option_keeps_place(&OptionCase {
        file: "wrapped.txt",
        text: wrapped_text(),
        option: "view.wrap",
        changed: json!(false),
        line: 16,
        column: false,
        walk: 0,
        later: None,
        layout_changes: true,
    });
}

#[test]
fn not_wrapping_keeps_the_cursor_at_the_start_of_a_line() {
    assert_option_keeps_place(&OptionCase {
        file: "wrapped.txt",
        text: wrapped_text(),
        option: "view.wrap",
        changed: json!(false),
        line: 16,
        column: true,
        walk: 0,
        later: Some(false),
        layout_changes: true,
    });
}

#[test]
fn not_wrapping_keeps_a_cursor_in_formatted_json() {
    assert_option_keeps_place(&OptionCase {
        file: "one.json",
        text: one_line_json(),
        option: "view.wrap",
        changed: json!(false),
        line: 1,
        column: true,
        walk: 40,
        later: None,
        layout_changes: false,
    });
}

// ---------------------------------------------------------------------
// Change marks that arrive after a reload
// ---------------------------------------------------------------------

/// A watcher that watches nothing: the system's may report the writing
/// of a file the test made just before opening it, late, and the reload
/// that follows would come between two screens.
struct NoWatch;

impl FileWatcher for NoWatch {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A viewer on `path` of `size`, on a session that watches nothing, with
/// a subscription to `git.finished`.
fn git_viewer(path: &str, size: Size) -> (EventLoop, Receiver<Published>) {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    session.set_watcher_factory(Box::new(|_| Ok(Box::new(NoWatch))));
    let finished = session.registry().bus().subscribe("git.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path, Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, finished)
}

/// Turns the loop, by a command, until `done` says so; fails with
/// `what` at the deadline.
fn turn_until(view: &mut EventLoop, what: &str, mut done: impl FnMut(&mut EventLoop) -> bool) {
    let give_up = Instant::now() + DEADLINE;
    loop {
        ok(view, "job.list", json!({}));
        if done(view) {
            return;
        }
        assert!(Instant::now() < give_up, "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A git command run to its end.
fn git_job(view: &mut EventLoop, method: &str) {
    let job = ok(view, method, json!({}))["job"]
        .as_str()
        .unwrap()
        .to_owned();
    turn_until(view, &format!("{method} did not end"), |view| {
        let status = ok(view, "job.status", json!({"job": job}));
        if status["state"] != "running" {
            assert_eq!(status["state"], "done", "{method}: {status}");
            return true;
        }
        false
    });
}

fn revision(view: &mut EventLoop, path: &str) -> Value {
    ok(view, "doc.info", json!({"path": path}))["revision"].clone()
}

/// Turns the loop until `git.finished` says the `git.marks` job for
/// `path` at `revision` is done.
fn wait_for_marks_job(
    view: &mut EventLoop,
    finished: &Receiver<Published>,
    path: &str,
    revision: &Value,
) {
    turn_until(view, "no git.marks job ended for the revision", |_| {
        finished.try_iter().any(|event| {
            let data = event.data;
            data["command"] == "git.marks"
                && data["state"] == "done"
                && data["result"]["path"] == path
                && data["result"]["revision"] == *revision
        })
    });
}

/// How the marks are known to have been taken: a mark on the screen
/// where a line that changed starts on a visible row, else the job's
/// end and a few more turns of the loop.
fn wait_for_marks(
    view: &mut EventLoop,
    finished: &Receiver<Published>,
    path: &str,
    revision: &Value,
    visible: bool,
) {
    wait_for_marks_job(view, finished, path, revision);
    if visible {
        turn_until(view, "no change mark on the screen", |view| {
            !marked(&body(view)).is_empty()
        });
    } else {
        for _ in 0..10 {
            ok(view, "rpc.ping", json!({}));
        }
    }
}

/// One file in a repository, committed as `committed` and changed to
/// `changed` in the work tree; a viewer that has asked git (so that the
/// marks come), has the file shown again and has its marks.
fn marked_viewer(
    name: &str,
    file: &str,
    committed: &str,
    changed: &str,
) -> (Repo, EventLoop, Receiver<Published>, String) {
    let mut repo = Repo::new(name);
    repo.write(file, committed.as_bytes());
    repo.commit("Add the file");
    repo.write(file, changed.as_bytes());
    let path = repo.path(file);
    let (mut view, finished) = git_viewer(&path, SIZE);
    git_job(&mut view, "git.status");
    ok(&mut view, "doc.open", json!({"path": path}));
    let first = revision(&mut view, &path);
    wait_for_marks(&mut view, &finished, &path, &first, false);
    (repo, view, finished, path)
}

/// `visible`: a line that changed starts on a row that is on the screen
/// at the place, so that its mark can be seen there.
struct MarksCase {
    file: &'static str,
    committed: String,
    changed: String,
    line: u64,
    column: bool,
    walk: usize,
    visible: bool,
}

/// Reloads the unchanged place and lets the marks come; the problems
/// found, in words. Before the reload the view has its marks, and it has
/// them again when the job ends, so those two screens are compared whole
/// but for the mark cells (blanked, in case the new marks differ). The
/// view in between, which has no mark column and other row widths, is
/// not looked at: the job may end before any command is answered, so
/// what it shows is not the same on every run.
fn marks_problems(case: &MarksCase) -> Vec<String> {
    let (_repo, mut view, finished, path) =
        marked_viewer("rl-marks", case.file, &case.committed, &case.changed);
    settle(
        &mut view,
        Path::new(&path),
        case.line,
        case.column,
        case.walk,
        case.column.then_some(true),
    );
    let before = spot(&mut view);
    if case.visible {
        assert!(
            !marked(&before.body).is_empty(),
            "premise: a change mark on the screen before the reload: {:#?}",
            before.body
        );
    }
    let first = revision(&mut view, &path);
    ok(&mut view, "doc.reload", json!({"path": path}));
    let second = revision(&mut view, &path);
    assert_ne!(first, second, "premise: the reload made another revision");
    wait_for_marks(&mut view, &finished, &path, &second, case.visible);
    let after = spot(&mut view);

    let mut problems = vec![];
    if (after.line, after.offset) != (before.line, before.offset) {
        problems.push(format!(
            "the cursor is on other text once the marks are there: {} -> {}",
            before.words(),
            after.words()
        ));
    }
    if after.row() != before.row() {
        problems.push(format!(
            "the cursor's screen row {} -> {}: {} -> {}",
            before.row(),
            after.row(),
            before.words(),
            after.words()
        ));
    }
    if after.top != before.top {
        problems.push(format!("the top {} -> {}", before.top, after.top));
    }
    if let Some(difference) = first_difference(
        &without_mark_cells(&before.body),
        &without_mark_cells(&after.body),
    ) {
        problems.push(format!("the screen is another one: {difference}"));
    }
    problems
}

fn assert_marks_keep_place(case: &MarksCase) {
    let problems = marks_problems(case);
    assert!(problems.is_empty(), "{:#?}", problems);
}

/// `text` with the lines `from..=to` (from 1) changed.
fn edited(text: &str, from: usize, to: usize) -> String {
    text.lines()
        .enumerate()
        .map(|(n, line)| {
            if (from..=to).contains(&(n + 1)) {
                format!("{line} edited\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

#[test]
fn marks_that_arrive_keep_the_place_in_wrapped_text() {
    let committed = wrapped_text();
    assert_marks_keep_place(&MarksCase {
        file: "wrapped.txt",
        changed: edited(&committed, 8, 24),
        committed,
        line: 14,
        column: true,
        walk: 0,
        visible: true,
    });
}

#[test]
fn marks_that_arrive_keep_the_place_in_hard_wrapped_markdown() {
    let committed = joined(30);
    assert_marks_keep_place(&MarksCase {
        file: "joined.md",
        changed: edited(&committed, 28, 50),
        committed,
        line: 36,
        column: true,
        walk: 0,
        visible: true,
    });
}

#[test]
fn marks_that_arrive_keep_the_place_in_formatted_one_line_json() {
    let committed = one_line_json();
    assert_marks_keep_place(&MarksCase {
        file: "one.json",
        changed: committed.replace("note", "memo"),
        committed,
        line: 1,
        column: true,
        walk: 40,
        visible: false,
    });
}

// ---------------------------------------------------------------------
// A formatting job that ends after a reload
// ---------------------------------------------------------------------

/// The size over which a job makes the plan (`INLINE_BYTES`).
const OVER: usize = 256 * 1024;

const RECORDS: usize = 2000;

/// Records of about 140 bytes, each key on a line of its own.
fn many_lines() -> String {
    let records: Vec<String> = (0..RECORDS)
        .map(|n| {
            format!(
                "{{\"seq\":{n},\n\"event\":\"record-{n}\",\n\"p\":\"{}\"}}",
                "x".repeat(100)
            )
        })
        .collect();
    format!("[\n{}\n]\n", records.join(",\n"))
}

fn formatted(view: &mut EventLoop) -> bool {
    info(view)["format"]["formatted"] == json!(true)
}

/// Turns the loop until the view shows the rows.
fn wait_formatted(view: &mut EventLoop) {
    turn_until(
        view,
        "the view never switched to the formatted rows",
        formatted,
    );
}

/// The gate a formatting job waits at before it makes its plan: open
/// until a test closes it.
#[derive(Clone)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn set(&self, open: bool) {
        *self.0.0.lock().unwrap() = open;
        self.0.1.notify_all();
    }

    fn wait(&self) {
        let mut open = self.0.0.lock().unwrap();
        while !*open {
            open = self.0.1.wait(open).unwrap();
        }
    }
}

/// A large JSON file shown formatted, with the top a long way down; the
/// jobs that make plans wait at the gate, which is open.
fn formatted_far_down() -> (EventLoop, tempfile::TempDir, std::path::PathBuf, Gate) {
    let text = many_lines();
    assert!(
        text.len() > OVER,
        "premise: the file needs a job: {}",
        text.len()
    );
    let (dir, path) = file("big.json", &text);
    let mut view = viewing_path(&path, SIZE, false);
    let gate = Gate(Arc::new((Mutex::new(true), Condvar::new())));
    let at = gate.clone();
    view.session_mut().hold_formatting(move || at.wait());
    ok(&mut view, "view.format", json!({"enabled": true}));
    wait_formatted(&mut view);
    for _ in 0..60 {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "page", "count": 1}),
        );
    }
    assert!(spot(&mut view).top > 500, "premise: the top is far down");
    (view, dir, path, gate)
}

/// The file with one record more, which is another revision.
fn grow(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let at = text.rfind(']').unwrap();
    let grown = format!("{},{{\"seq\":-1}}]\n", text[..at].trim_end());
    std::fs::write(path, grown).unwrap();
}

fn reload(view: &mut EventLoop, path: &Path) {
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
    read_whole(view);
}

fn pending(view: &mut EventLoop) -> bool {
    info(view)["format"]["reason"] == json!("pending")
}

#[test]
fn the_sideways_scroll_is_kept_when_a_formatting_job_ends_after_a_reload() {
    let (mut view, _dir, path, gate) = formatted_far_down();
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    ok(&mut view, "view.hscroll", json!({"count": 5}));
    let before = spot(&mut view);
    assert_eq!(before.hscroll, 5, "premise: scrolled sideways");
    gate.set(false);
    grow(&path);
    reload(&mut view, &path);
    assert!(
        pending(&mut view),
        "premise: the job is running: {}",
        info(&mut view)
    );
    let during = spot(&mut view);
    assert_eq!(
        (during.hscroll, during.line),
        (before.hscroll, before.line),
        "premise: the reload alone kept the sideways scroll and the line"
    );
    gate.set(true);
    wait_formatted(&mut view);
    let after = spot(&mut view);
    let mut problems = vec![];
    if after.hscroll != before.hscroll {
        problems.push(format!(
            "the sideways scroll {} -> {}",
            before.hscroll, after.hscroll
        ));
    }
    if (after.top, after.index) != (before.top, before.index) {
        problems.push(format!("the place {} -> {}", before.words(), after.words()));
    }
    if let Some(difference) = first_difference(&before.body, &after.body) {
        problems.push(format!("the screen {difference}"));
    }
    assert!(problems.is_empty(), "{:#?}", problems);
}

/// A resize while the job runs: the cursor stays on its text, while it
/// runs and after it ends, and on its row of the screen after it ends.
fn assert_resize_keeps_text(to: Size) {
    let (mut view, _dir, path, gate) = formatted_far_down();
    ok(&mut view, "view.column", json!({"enabled": true}));
    let before = spot(&mut view);
    gate.set(false);
    grow(&path);
    reload(&mut view, &path);
    assert!(
        pending(&mut view),
        "premise: the job is running: {}",
        info(&mut view)
    );
    let held = spot(&mut view);
    assert_eq!(
        (held.line, held.offset),
        (before.line, before.offset),
        "premise: the reload alone kept the text"
    );
    view.sender().send(Event::Resize(to)).unwrap();
    view.turn().unwrap();
    assert_eq!(
        info(&mut view)["size"]["cols"],
        json!(to.width),
        "premise: the view has the new size"
    );
    assert!(pending(&mut view), "premise: the job is still running");
    let resized = spot(&mut view);
    let mut problems = vec![];
    if (resized.line, resized.offset) != (before.line, before.offset) {
        problems.push(format!(
            "the cursor is on other text after the resize, while the job runs: {} -> {}",
            before.words(),
            resized.words()
        ));
    }
    gate.set(true);
    wait_formatted(&mut view);
    let after = spot(&mut view);
    if (after.line, after.offset) != (before.line, before.offset) {
        problems.push(format!(
            "the cursor is on other text once the job ends: {} -> {}",
            before.words(),
            after.words()
        ));
    }
    if after.row() != before.row() {
        problems.push(format!(
            "the cursor's screen row {} -> {} once the job ends",
            before.row(),
            after.row()
        ));
    }
    assert!(problems.is_empty(), "{:#?}", problems);
}

#[test]
fn a_resize_to_fewer_columns_while_the_job_runs_keeps_the_cursor_on_its_text() {
    assert_resize_keeps_text(Size {
        width: 50,
        height: 20,
    });
}

#[test]
fn a_resize_to_more_columns_while_the_job_runs_keeps_the_cursor_on_its_text() {
    assert_resize_keeps_text(Size {
        width: 80,
        height: 20,
    });
}

#[test]
fn a_resize_to_more_rows_while_the_job_runs_keeps_the_cursor_on_its_text() {
    assert_resize_keeps_text(Size {
        width: 60,
        height: 30,
    });
}

// ---------------------------------------------------------------------
// The column cursor at the top of a table
// ---------------------------------------------------------------------

#[test]
fn the_first_reload_with_the_column_cursor_at_the_top_of_a_csv_file_moves_nothing() {
    let csv: String = (1..=40)
        .map(|n| format!("{n},{},{}\n", "a b ".repeat(n % 17), "zz ".repeat(n % 29)))
        .collect();
    let (_dir, path) = file("t.csv", &csv);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut view = viewing_path(&path, size, false);
    ok(&mut view, "view.column", json!({"enabled": true}));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 1}),
    );
    let before = spot(&mut view);
    assert_eq!(
        (before.top, before.index),
        (0, 1),
        "premise: the cursor is on the rule under the header: {}",
        before.words()
    );
    let mut problems = vec![];
    for round in 1..=2 {
        reload(&mut view, &path);
        let after = spot(&mut view);
        if after != before {
            problems.push(format!(
                "reload {round}: {} -> {}{}",
                before.words(),
                after.words(),
                first_difference(&before.body, &after.body)
                    .map(|difference| format!("; the screen {difference}"))
                    .unwrap_or_default()
            ));
        }
    }
    assert!(problems.is_empty(), "{:#?}", problems);
}
