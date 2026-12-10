//! Moving between the hunks of a `diff` document (git 2,
//! hunk-navigation): `view.goto target=hunk direction=next|prev`, and
//! `target=heading`, which steps the same way since the hunks are the
//! diff's outline; the contents pane listing the hunks. The fixture
//! repositories are built with the real `git` (the core tests'
//! `git_support`, [`Repo`]) and diffed with `git.diff`, or shown with
//! `git.show`, on the virtual client.
//!
//! Where a hunk is: the source line of its `@@` line in the diff
//! document, read from the document's text, never written out here (the
//! reader's git configuration may change the `@@` lines). `view.goto`
//! answers the top layout line and its source line (`line`), and
//! `view.cursor` the cursor's source line: both are the hunk's `@@` line
//! after a step to it.
//!
//! The viewer is 120 columns by 16 rows: the breadcrumbs bar, then the
//! document (and a pane's title row and its rows), then the status line.
//! A pane takes the first 32 columns.

#![cfg(unix)]

#[path = "../../codeless-core/tests/git_support/mod.rs"]
mod git_support;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use git_support::Repo;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const HEIGHT: u16 = 16;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing(path: &str) -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 120,
        height: HEIGHT,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop.open(path, Glyphs::Unicode).unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params.clone())
        .unwrap_or_else(|error| panic!("{method} {params}: {error}"))
}

fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// Starts the job `method` with `params` and turns the loop until it
/// has ended, which it must have done well.
fn run_job(event_loop: &mut EventLoop, method: &str, params: Value) {
    let handle = ok(event_loop, method, params);
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let give_up = Instant::now() + TIMEOUT;
    loop {
        let status = ok(event_loop, "job.status", json!({ "job": job }));
        if status["state"] != "running" {
            assert_eq!(status["state"], "done", "{method}: {status}");
            return;
        }
        assert!(Instant::now() < give_up, "{method} did not end: {status}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `git.diff path=<path>`, which makes the diff current.
fn diff(event_loop: &mut EventLoop, path: &str) {
    run_job(event_loop, "git.diff", json!({ "path": path }));
    assert_eq!(
        ok(event_loop, "doc.info", json!({}))["path"],
        format!("git:diff:{path}")
    );
}

/// The source lines (from 1) of the current document's lines that
/// start with `prefix`, in order.
fn lines_starting(event_loop: &mut EventLoop, prefix: &str) -> Vec<u64> {
    let text = ok(event_loop, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with(prefix))
        .map(|(index, _)| u64::try_from(index + 1).unwrap())
        .collect()
}

/// The source lines of the current diff's `@@` lines.
fn hunks(event_loop: &mut EventLoop) -> Vec<u64> {
    lines_starting(event_loop, "@@ -")
}

/// The texts of the current diff's `@@` lines.
fn hunk_texts(event_loop: &mut EventLoop) -> Vec<String> {
    let text = ok(event_loop, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    text.lines()
        .filter(|line| line.starts_with("@@ -"))
        .map(str::to_owned)
        .collect()
}

/// `long.txt`, 60 lines `line 1` to `line 60`.
fn long_text() -> String {
    (1..=60).map(|n| format!("line {n}\n")).collect()
}

/// A repository with [`long_text`] committed as `long.txt`, then lines
/// 5, 30 and 55 changed in the work tree: three hunks, far apart.
fn three_hunks(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    repo.write("long.txt", long_text().as_bytes());
    repo.commit("Add long");
    let changed = long_text()
        .replace("line 5\n", "line five\n")
        .replace("line 30\n", "line thirty\n")
        .replace("line 55\n", "line fifty-five\n");
    repo.write("long.txt", changed.as_bytes());
    repo
}

/// A viewer on the diff of [`three_hunks`]'s `long.txt`, and the source
/// lines of its three `@@` lines.
fn three_hunks_viewed(name: &str) -> (Repo, EventLoop, Vec<u64>) {
    let repo = three_hunks(name);
    let file = repo.path("long.txt");
    let mut view = viewing(&file);
    diff(&mut view, &file);
    let hunks = hunks(&mut view);
    assert_eq!(hunks.len(), 3, "the fixture has three hunks");
    (repo, view, hunks)
}

/// `view.goto target=<target> direction=<direction>`, with `count` when
/// given.
fn step(
    event_loop: &mut EventLoop,
    target: &str,
    direction: &str,
    count: Option<u64>,
) -> Result<Value, Value> {
    let mut params = json!({ "target": target, "direction": direction });
    if let Some(count) = count {
        params["count"] = json!(count);
    }
    dispatch(event_loop, "view.goto", params)
}

/// Puts the cursor on source line `line`, as a reader who has gone there.
fn go_to(event_loop: &mut EventLoop, line: u64) {
    ok(
        event_loop,
        "view.goto",
        json!({ "target": "line", "value": line }),
    );
    assert_eq!(cursor_line(event_loop), line);
}

fn cursor_line(event_loop: &mut EventLoop) -> u64 {
    ok(event_loop, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap()
}

/// Where the view is: the top layout line, the cursor's source line and
/// the cursor's layout line.
fn position(event_loop: &mut EventLoop) -> (Value, Value, Value) {
    let info = ok(event_loop, "view.info", json!({}));
    let cursor = ok(event_loop, "view.cursor", json!({}));
    (
        info["top"].clone(),
        cursor["line"].clone(),
        cursor["index"].clone(),
    )
}

/// Steps with `target` and checks that the step reports `line` as the
/// source line and leaves the cursor there.
fn assert_steps_to(
    event_loop: &mut EventLoop,
    target: &str,
    direction: &str,
    count: Option<u64>,
    line: u64,
) {
    let moved = step(event_loop, target, direction, count);
    let moved = moved.unwrap_or_else(|error| {
        panic!("view.goto target={target} direction={direction} count={count:?}: {error}")
    });
    assert_eq!(
        moved["line"], line,
        "target={target} direction={direction} count={count:?} reports {moved}"
    );
    assert_eq!(
        cursor_line(event_loop),
        line,
        "target={target} direction={direction} count={count:?}: the cursor"
    );
}

/// Checks that a step with `target` is error 1002 `view.no_hunk`.
fn assert_no_hunk(event_loop: &mut EventLoop, direction: &str, what: &str) {
    let error = step(event_loop, "hunk", direction, None)
        .expect_err(&format!("{what}: direction={direction} is an error"));
    assert_eq!(error["code"], 1002, "{what}: {error}");
    assert_eq!(error["data"]["kind"], "view.no_hunk", "{what}: {error}");
}

/// The pane's rows: the first 31 columns of each row below its title,
/// trailing blanks trimmed, no empty rows.
fn pane_rows(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .skip(2)
        .take(usize::from(HEIGHT) - 3)
        .map(|row| {
            row.chars()
                .take(31)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

// Criterion 1: the contents pane shows the hunks (the outline itself is
// the core's test, `crates/codeless-core/tests/git_diff_outline.rs`).

#[test]
fn the_contents_pane_lists_the_three_hunks_by_their_at_at_lines() {
    let (_repo, mut view, _) = three_hunks_viewed("hunk-pane");
    let texts = hunk_texts(&mut view);
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let rows = pane_rows(&screen(&mut view));
    // The marker column and the two columns of the fold glyph (a
    // heading without children has none) come before the text.
    let names: Vec<String> = rows
        .iter()
        .map(|row| row.chars().skip(3).collect())
        .collect();
    assert_eq!(names, texts, "the pane's rows: {rows:#?}");
}

// Criterion 2: from the first hunk, `target=hunk direction=next` twice
// reports the third hunk's `@@` line; `count=2` in one call;
// `target=heading` steps the same way.

#[test]
fn hunk_next_twice_from_the_first_hunk_reports_the_third_hunk_s_at_at_line() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-next");
    go_to(&mut view, hunks[0]);
    assert_steps_to(&mut view, "hunk", "next", None, hunks[1]);
    assert_steps_to(&mut view, "hunk", "next", None, hunks[2]);
}

#[test]
fn hunk_next_with_count_2_from_the_first_hunk_goes_to_the_third_in_one_call() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-count");
    go_to(&mut view, hunks[0]);
    assert_steps_to(&mut view, "hunk", "next", Some(2), hunks[2]);
}

#[test]
fn hunk_prev_steps_back_one_hunk_and_with_count_2_two() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-prev");
    go_to(&mut view, hunks[2]);
    assert_steps_to(&mut view, "hunk", "prev", None, hunks[1]);
    go_to(&mut view, hunks[2]);
    assert_steps_to(&mut view, "hunk", "prev", Some(2), hunks[0]);
}

#[test]
fn heading_motion_steps_between_the_hunks_the_same_way() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-heading");
    go_to(&mut view, hunks[0]);
    assert_steps_to(&mut view, "heading", "next", None, hunks[1]);
    assert_steps_to(&mut view, "heading", "next", None, hunks[2]);
    assert_steps_to(&mut view, "heading", "prev", None, hunks[1]);
    go_to(&mut view, hunks[0]);
    assert_steps_to(&mut view, "heading", "next", Some(2), hunks[2]);
}

// Criterion 3: at the ends, 1002 `view.no_hunk`, the position kept.

#[test]
fn hunk_next_from_the_last_hunk_is_1002_no_hunk_and_stays_there() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-last");
    go_to(&mut view, hunks[0]);
    assert_steps_to(&mut view, "hunk", "next", Some(2), hunks[2]);
    let before = position(&mut view);
    assert_no_hunk(&mut view, "next", "from the last hunk");
    assert_eq!(position(&mut view), before, "the position is kept");
    assert_eq!(cursor_line(&mut view), hunks[2]);
}

#[test]
fn hunk_prev_from_the_first_hunk_is_1002_no_hunk_and_stays_there() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-first");
    go_to(&mut view, hunks[0]);
    let before = position(&mut view);
    assert_no_hunk(&mut view, "prev", "from the first hunk");
    assert_eq!(position(&mut view), before, "the position is kept");
    assert_eq!(cursor_line(&mut view), hunks[0]);
}

#[test]
fn the_no_hunk_message_says_after_for_next_and_before_for_prev() {
    let (_repo, mut view, hunks) = three_hunks_viewed("hunk-message");
    go_to(&mut view, hunks[2]);
    let error = step(&mut view, "hunk", "next", None).unwrap_err();
    assert_eq!(error["message"], "no hunk after this position", "{error}");
    go_to(&mut view, hunks[0]);
    let error = step(&mut view, "hunk", "prev", None).unwrap_err();
    assert_eq!(error["message"], "no hunk before this position", "{error}");
}

// Criterion 4: in a document that is not a diff, and in a diff of one
// notice line, 1002 `view.no_hunk`.

#[test]
fn hunk_motion_in_a_text_document_is_1002_no_hunk() {
    let repo = three_hunks("hunk-text");
    let mut view = viewing(&repo.path("long.txt"));
    assert_eq!(ok(&mut view, "doc.info", json!({}))["kind"], "text");
    go_to(&mut view, 10);
    let before = position(&mut view);
    assert_no_hunk(&mut view, "next", "a text document");
    assert_no_hunk(&mut view, "prev", "a text document");
    assert_eq!(position(&mut view), before, "the position is kept");
}

#[test]
fn hunk_motion_in_a_markdown_document_with_headings_is_1002_no_hunk() {
    let repo = Repo::new("hunk-markdown");
    repo.write(
        "notes.md",
        b"# One\n\ntext\n\n# Two\n\ntext\n\n# Three\n\ntext\n",
    );
    let mut view = viewing(&repo.path("notes.md"));
    assert_eq!(ok(&mut view, "doc.info", json!({}))["kind"], "markdown");
    let before = position(&mut view);
    assert_no_hunk(&mut view, "next", "a markdown document");
    assert_eq!(position(&mut view), before, "the position is kept");
}

#[test]
fn hunk_motion_in_a_diff_of_no_changes_is_1002_no_hunk() {
    let mut repo = Repo::new("hunk-unchanged");
    repo.write("notes.txt", b"one\ntwo\n");
    repo.commit("Add notes");
    let file = repo.path("notes.txt");
    let mut view = viewing(&file);
    diff(&mut view, &file);
    let text = ok(&mut view, "doc.text", json!({}))["text"].clone();
    assert_eq!(text, "no changes\n", "the diff is the one notice line");
    assert_no_hunk(&mut view, "next", "a diff of no changes");
    assert_no_hunk(&mut view, "prev", "a diff of no changes");
}

// Criterion 6: in `git.show`'s diff of two files, `target=hunk` steps
// from the last hunk of the first file to the first hunk of the second;
// `target=heading` steps over the second file's own heading on the way.

/// A repository whose `HEAD` commit changes two files: `a.txt` (lines
/// 3 and 35, two hunks) and `docs/b.txt` (line 3, one hunk).
fn two_files(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    let text: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    repo.write("a.txt", text.as_bytes());
    repo.write("docs/b.txt", text.as_bytes());
    repo.commit("Add two files");
    let a = text
        .replace("line 3\n", "line three\n")
        .replace("line 35\n", "line thirty-five\n");
    repo.write("a.txt", a.as_bytes());
    repo.write(
        "docs/b.txt",
        text.replace("line 3\n", "line three\n").as_bytes(),
    );
    repo.commit("Change two files");
    repo
}

/// A viewer on `git.show id=HEAD` of [`two_files`], the source lines of
/// its `@@` lines and of its `diff --git` lines.
fn two_files_shown(name: &str) -> (Repo, EventLoop, Vec<u64>, Vec<u64>) {
    let repo = two_files(name);
    let mut view = viewing(&repo.path("a.txt"));
    run_job(&mut view, "git.show", json!({ "id": "HEAD" }));
    assert_eq!(
        ok(&mut view, "doc.info", json!({}))["path"],
        "git:show:HEAD"
    );
    let hunks = hunks(&mut view);
    let files = lines_starting(&mut view, "diff --git ");
    assert_eq!(hunks.len(), 3, "two hunks in a.txt, one in docs/b.txt");
    assert_eq!(files.len(), 2);
    assert!(
        hunks[1] < files[1] && files[1] < hunks[2],
        "{hunks:?} {files:?}"
    );
    (repo, view, hunks, files)
}

#[test]
fn hunk_next_from_the_first_file_s_last_hunk_goes_to_the_second_file_s_first() {
    let (_repo, mut view, hunks, _) = two_files_shown("hunk-show");
    go_to(&mut view, hunks[1]);
    assert_steps_to(&mut view, "hunk", "next", None, hunks[2]);
    assert_steps_to(&mut view, "hunk", "prev", None, hunks[1]);
    go_to(&mut view, hunks[0]);
    assert_steps_to(&mut view, "hunk", "next", Some(2), hunks[2]);
    assert_no_hunk(&mut view, "next", "from the last hunk of the last file");
}

#[test]
fn heading_next_from_the_first_file_s_last_hunk_goes_to_the_second_file() {
    let (_repo, mut view, hunks, files) = two_files_shown("hunk-show-heading");
    go_to(&mut view, hunks[1]);
    assert_steps_to(&mut view, "heading", "next", None, files[1]);
    assert_steps_to(&mut view, "heading", "next", None, hunks[2]);
}

#[test]
fn a_diff_of_files_with_no_hunk_has_no_hunk_to_step_to() {
    // Two new binary files: the diff has a heading for each file and no
    // `@@` line, so there is no hunk, though the headings are the
    // deepest level there is.
    let mut repo = Repo::new("hunk-binary");
    repo.write("a.bin", b"\0one");
    repo.write("b.bin", b"\0two");
    repo.commit("Add two binary files");
    let mut view = viewing(&repo.path("a.bin"));
    run_job(&mut view, "git.show", json!({ "id": "HEAD" }));
    assert_eq!(
        ok(&mut view, "doc.info", json!({}))["path"],
        "git:show:HEAD"
    );
    assert_eq!(lines_starting(&mut view, "diff --git ").len(), 2);
    assert!(hunks(&mut view).is_empty());
    go_to(&mut view, 1);
    assert_no_hunk(&mut view, "next", "a diff of two binary files");
    assert_no_hunk(&mut view, "prev", "a diff of two binary files");
}

// Criterion 5: a hunk header's context (the text after the second `@@`,
// a line of the file that git chose) with a raw ESC byte is listed in
// the contents pane with `^[`, never the byte.

/// A repository with `notes.txt` committed: a first line with a raw ESC
/// byte (git's function context for a hunk below it, since it starts
/// with a letter), then ten indented lines; the last of them changed in
/// the work tree, far enough below that no ordinary context setting
/// reaches the first line.
fn escape_header_repo(name: &str) -> Repo {
    let mut repo = Repo::new(name);
    let indented: String = (1..=10).map(|n| format!("  item {n}\n")).collect();
    let mut text = b"red \x1b[31mALERT\x1b[0m done\n".to_vec();
    text.extend_from_slice(indented.as_bytes());
    repo.write("notes.txt", &text);
    repo.commit("Add notes");
    let mut changed = b"red \x1b[31mALERT\x1b[0m done\n".to_vec();
    changed.extend_from_slice(indented.replace("  item 10\n", "  item ten\n").as_bytes());
    repo.write("notes.txt", &changed);
    repo
}

#[test]
fn a_hunk_header_s_context_with_an_esc_is_listed_in_the_pane_in_caret_form_never_the_byte() {
    let repo = escape_header_repo("hunk-esc");
    let file = repo.path("notes.txt");
    let mut view = viewing(&file);
    diff(&mut view, &file);
    let texts = hunk_texts(&mut view);
    assert_eq!(texts.len(), 1, "one hunk: {texts:?}");
    assert!(
        texts[0].ends_with(" @@ red ^[[31mALERT^[[0m done"),
        "git puts the line with the ESC in the `@@` line: {texts:?}"
    );
    ok(&mut view, "pane.open", json!({"name": "toc"}));
    let lines = screen(&mut view);
    for (y, line) in lines.iter().enumerate() {
        let pane: String = line.chars().take(32).collect();
        assert!(
            !pane.contains('\x1b'),
            "a raw ESC in pane row {y}: {pane:?}"
        );
        assert!(!line.contains('\x1b'), "a raw ESC in row {y}: {line:?}");
    }
    let rows = pane_rows(&lines);
    assert_eq!(rows.len(), 1, "the one hunk, one row: {rows:#?}");
    let name: String = rows[0].chars().skip(3).collect();
    assert!(
        name.starts_with("@@ -"),
        "the row is the `@@` line: {rows:#?}"
    );
    assert!(
        name.contains(" @@ red ^["),
        "the ESC in caret form: {rows:#?}"
    );
}
