//! The viewer when the file under it is rewritten (markdown 5,
//! `reload-in-the-viewer`): `doc.reload` as the watcher posts it, an
//! event with no reply, and then the frame.
//!
//! The viewer is 100 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line. The real watcher is tested in `reload`;
//! here the event is posted by the test, which never waits on the
//! filesystem, and the watcher's poster is replaced by one that does
//! nothing. The directory is named without the word the status line
//! is searched for.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 100,
    height: 12,
};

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

struct Fixture {
    view: EventLoop,
    path: PathBuf,
    reloaded: Receiver<Published>,
    size: Size,
    _tmp: tempfile::TempDir,
}

/// A viewer on `name` holding `text`, after the first frame.
fn fixture(name: &str, text: &str) -> Fixture {
    fixture_at(name, text, SIZE.width)
}

/// The same, `width` columns wide.
fn fixture_at(name: &str, text: &str, width: u16) -> Fixture {
    let size = Size { width, ..SIZE };
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-rv-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let reloaded = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    // The loop posts what the watcher sees; the test posts its own
    // reload, so that one rewrite is exactly one reload.
    view.session_mut().set_change_poster(|_| {});
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        path,
        reloaded,
        size,
        _tmp: tmp,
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

impl Fixture {
    /// Rewrites the file and posts the `doc.reload` the watcher would
    /// post, then turns the loop once: the event is the next one, so
    /// that turn is its effect, frame included.
    fn rewrite(&mut self, text: &str) {
        std::fs::write(&self.path, text).unwrap();
        self.view
            .sender()
            .send(Event::Command {
                method: "doc.reload".into(),
                params: json!({"path": self.path.to_str().unwrap()}),
                reply: None,
            })
            .unwrap();
        self.view.turn().unwrap();
        let event = self.reloaded.try_recv().expect("the file was reloaded");
        assert_eq!(event.data["revision"], 2);
    }

    /// The rows of the frame as it is now, without turning the loop.
    fn rows(&mut self) -> Vec<String> {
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

    fn row_of(&mut self, text: &str) -> usize {
        let rows = self.rows();
        rows.iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("{text:?} is not on the screen: {rows:#?}"))
    }

    fn status(&mut self) -> String {
        self.rows().pop().unwrap()
    }

    fn info(&mut self) -> Value {
        ok(&mut self.view, "view.info", json!({}))
    }

    fn history_len(&mut self) -> usize {
        ok(&mut self.view, "nav.history", json!({}))["entries"]
            .as_array()
            .unwrap()
            .len()
    }

    fn goto_line(&mut self, line: usize) {
        ok(
            &mut self.view,
            "view.goto",
            json!({"target": "line", "value": line}),
        );
    }
}

/// Fifteen sections of four source lines each after the title and a
/// blank line; `## Section n` is on line `3 + 4 * (n - 1)`. `above`
/// extra paragraphs sit between the title and the first section.
fn sections(above: usize) -> String {
    let mut text = String::from("# Title\n\n");
    for n in 1..=above {
        text.push_str(&format!("Inserted {n}.\n\n"));
    }
    for n in 1..=15 {
        text.push_str(&format!("## Section {n}\n\nText of section {n}.\n\n"));
    }
    text
}

#[test]
fn a_markdown_view_stays_on_its_section_when_lines_are_inserted_above_it() {
    let mut f = fixture("notes.md", &sections(0));
    f.goto_line(3 + 4 * 7);
    let row = f.row_of("Section 8");
    let before = f.info();
    let history = f.history_len();
    f.rewrite(&sections(10));
    assert_eq!(
        f.row_of("Section 8"),
        row,
        "the same heading at the same row: {:#?}",
        f.rows()
    );
    let after = f.info();
    assert_eq!(after["cursor"], 3 + 4 * 7 + 20, "{after}");
    assert!(
        after["top"].as_u64() > before["top"].as_u64(),
        "the top line is the new one: {before} {after}"
    );
    assert_eq!(f.history_len(), history, "no history entry");
}

#[test]
fn a_source_view_stays_on_its_line_and_the_gutter_shows_the_new_number() {
    let code = |above: usize| {
        let mut text = String::new();
        for n in 1..=above {
            text.push_str(&format!("// inserted {n}\n"));
        }
        for n in 1..=40 {
            text.push_str(&format!("let marker_{n} = {n};\n"));
        }
        text
    };
    let mut f = fixture("code.rs", &code(0));
    ok(
        &mut f.view,
        "config.toggle",
        json!({"name": "view.line_numbers"}),
    );
    f.goto_line(21);
    let row = f.row_of("marker_21");
    assert!(
        f.rows()[row].trim_start().starts_with("21 "),
        "{:#?}",
        f.rows()
    );
    let history = f.history_len();
    f.rewrite(&code(20));
    assert_eq!(f.row_of("marker_21"), row, "{:#?}", f.rows());
    assert!(
        f.rows()[row].trim_start().starts_with("41 "),
        "the new line number: {:#?}",
        f.rows()
    );
    assert_eq!(f.info()["cursor"], 41);
    assert_eq!(f.history_len(), history);
}

const LINE: &str = "let a_long_line = call(first_argument, second_argument, third_argument);";

/// A code block that is the second block of the document, so that its
/// id is the same in every text; `extra` lines are added to the
/// paragraph above it.
fn with_code(extra: usize) -> String {
    let mut text = String::from("# Title\n\nintro\n");
    for n in 1..=extra {
        text.push_str(&format!("more {n}\n"));
    }
    text.push_str(&format!("\n```\n{LINE}\n```\n\nafter\n"));
    text
}

impl Fixture {
    fn shows(&mut self, text: &str) -> bool {
        self.rows().iter().any(|row| row.contains(text))
    }
}

#[test]
fn a_code_block_keeps_its_wrap_mode_across_a_reload() {
    let mut f = fixture_at("block.md", &with_code(0), 40);
    ok(&mut f.view, "view.cursor", json!({"line": 6}));
    ok(&mut f.view, "view.wrap", json!({"enabled": false}));
    assert!(
        f.shows("a_long_line") && !f.shows("third_argument"),
        "scrolled"
    );
    f.rewrite(&with_code(3));
    assert!(
        f.shows("a_long_line") && !f.shows("third_argument"),
        "still scrolled, not wrapped: {:#?}",
        f.rows()
    );
}

/// The byte offset of character `col` (from 1) of line `line` (from 1).
fn offset_of(text: &str, line: usize, col: usize) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    start + col - 1
}

#[test]
fn the_selection_ends_and_the_column_cursor_stays_on_at_the_re_anchored_place() {
    let mut f = fixture("column.md", &with_code(0));
    ok(&mut f.view, "view.column", json!({"enabled": true}));
    ok(&mut f.view, "view.cursor", json!({"line": 6, "col": 5}));
    ok(&mut f.view, "sel.start", json!({"mode": "char"}));
    ok(
        &mut f.view,
        "view.goto",
        json!({"target": "char", "direction": "next", "count": 3}),
    );
    assert_eq!(ok(&mut f.view, "sel.get", json!({}))["text"], "a_lo");
    let new = with_code(3);
    f.rewrite(&new);
    let error = dispatch(&mut f.view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "the selection is cleared: {error}");
    let at = ok(&mut f.view, "view.cursor", json!({}));
    assert_eq!(at["line"], 9, "{at}");
    assert_eq!(
        at["col"], 8,
        "three characters on from where it was placed: {at}"
    );
    assert_eq!(at["offset"], offset_of(&new, 9, 8), "{at}");
}

#[test]
fn the_status_line_says_reloaded() {
    let mut f = fixture("notes.md", &sections(0));
    assert!(!f.status().contains("reloaded"), "{}", f.status());
    f.goto_line(3 + 4 * 7);
    f.rewrite(&sections(10));
    let status = f.status();
    assert!(status.contains("reloaded"), "{status:?}");
    assert!(
        !status.contains("place found"),
        "found by its text: {status:?}"
    );
}

#[test]
fn the_status_line_names_the_heading_when_the_place_was_found_by_it() {
    let before = "# Title\n\n## Alpha\n\nfirst text\nsecond text\n\n## Beta\n\nlast\n";
    let after = "# Title\n\n## Alpha\n\nnothing is left\nof that text\n\n## Beta\n\nlast\n";
    let mut f = fixture("notes.md", before);
    f.goto_line(6);
    f.rewrite(after);
    let status = f.status();
    assert!(
        status.contains("reloaded; place found by heading"),
        "{status:?}"
    );
    assert_eq!(f.info()["cursor"], 3);
}

#[test]
fn the_status_line_names_the_line_when_the_place_was_found_by_it() {
    let mut f = fixture("plain.txt", "one\ntwo\nthree\nfour\nfive\n");
    f.goto_line(3);
    f.rewrite("a\nb\nc\nd\ne\nf\n");
    let status = f.status();
    assert!(
        status.contains("reloaded; place found by line"),
        "{status:?}"
    );
    assert_eq!(f.info()["cursor"], 3);
}

#[test]
fn a_reload_of_a_file_that_is_gone_says_nothing_and_the_document_stays() {
    let mut f = fixture("notes.md", &sections(0));
    f.goto_line(3 + 4 * 7);
    let row = f.row_of("Section 8");
    std::fs::remove_file(&f.path).unwrap();
    let (reply, answer) = mpsc::channel();
    f.view
        .sender()
        .send(Event::Command {
            method: "doc.reload".into(),
            params: json!({"path": f.path.to_str().unwrap()}),
            reply: Some(reply),
        })
        .unwrap();
    f.view.turn().unwrap();
    assert_eq!(answer.try_recv().unwrap().unwrap_err().code(), 1001);
    assert!(!f.status().contains("reloaded"), "{}", f.status());
    assert_eq!(f.row_of("Section 8"), row);
    std::fs::write(&f.path, sections(10)).unwrap();
    ok(&mut f.view, "doc.reload", json!({}));
    assert!(f.status().contains("reloaded"), "{}", f.status());
}

/// Paragraphs 1 to 30, source line `2n - 1` for paragraph `n`; `mark
/// here` is paragraph 8; with `above` the file has ten paragraphs more
/// above it, and `mark new` is added after it.
fn paragraphs(changed: bool) -> String {
    let mut text = String::new();
    if changed {
        for n in 1..=10 {
            text.push_str(&format!("inserted {n}\n\n"));
        }
    }
    for n in 1..=30 {
        match n {
            8 => text.push_str("mark here\n\n"),
            9 if changed => text.push_str("mark new\n\n"),
            _ => text.push_str(&format!("paragraph {n}\n\n")),
        }
    }
    text
}

fn key(f: &mut Fixture, notation: &str) {
    f.view
        .sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    f.view.turn().unwrap();
}

#[test]
fn a_reload_leaves_an_open_search_prompt_open_with_its_text() {
    let mut f = fixture("search.md", &paragraphs(false));
    key(&mut f, "/");
    for c in ["m", "a", "r", "k"] {
        key(&mut f, c);
    }
    assert!(
        f.status().trim_start().starts_with("/mark"),
        "{}",
        f.status()
    );
    f.rewrite(&paragraphs(true));
    assert!(
        f.status().trim_start().starts_with("/mark"),
        "the prompt is open with its text: {:?}",
        f.status()
    );
}

#[test]
fn search_next_after_a_reload_with_a_prompt_open_searches_the_new_text() {
    let mut f = fixture("search.md", &paragraphs(false));
    key(&mut f, "/");
    for c in ["m", "a", "r", "k"] {
        key(&mut f, c);
    }
    key(&mut f, "enter");
    assert_eq!(f.info()["cursor"], 15);
    key(&mut f, ":");
    key(&mut f, "g");
    f.rewrite(&paragraphs(true));
    assert!(
        f.status().trim_start().starts_with(":g"),
        "the prompt is open with its text: {:?}",
        f.status()
    );
    assert_eq!(f.info()["cursor"], 35, "mark here, re-anchored");
    ok(&mut f.view, "search.next", json!({}));
    assert_eq!(f.info()["cursor"], 37, "mark new, which the old text lacks");
}

/// The viewer on `paragraphs(false)` with the cursor on paragraph 5
/// (line 9), after `typed` was typed into the prompt `open` opened.
fn prompted(name: &str, open: &str, typed: &[&str]) -> (Fixture, usize) {
    let mut f = fixture(name, &paragraphs(false));
    f.goto_line(9);
    let row = f.row_of("paragraph 5");
    key(&mut f, open);
    for c in typed {
        key(&mut f, c);
    }
    (f, row)
}

#[test]
fn escape_from_a_search_prompt_open_across_a_reload_shows_the_re_anchored_start() {
    let (mut f, row) = prompted("esc.md", "/", &["m", "a", "r", "k"]);
    assert_eq!(f.info()["cursor"], 15);
    f.rewrite(&paragraphs(true));
    key(&mut f, "esc");
    assert_eq!(f.info()["cursor"], 29, "paragraph 5, twenty lines down");
    assert_eq!(f.row_of("paragraph 5"), row, "{:#?}", f.rows());
}

#[test]
fn enter_in_a_search_prompt_open_across_a_reload_shows_the_re_anchored_match() {
    let (mut f, _) = prompted("enter.md", "/", &["m", "a", "r", "k"]);
    f.rewrite(&paragraphs(true));
    key(&mut f, "enter");
    assert_eq!(f.info()["cursor"], 35, "{:#?}", f.rows());
    f.row_of("mark here");
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.info()["cursor"], 29, "back to the re-anchored start");
}

#[test]
fn escape_from_the_command_prompt_open_across_a_reload_stays_on_the_re_anchored_place() {
    let (mut f, row) = prompted("cmd.md", ":", &["g"]);
    f.rewrite(&paragraphs(true));
    assert_eq!(f.info()["cursor"], 29);
    key(&mut f, "esc");
    assert_eq!(f.info()["cursor"], 29, "not the old line number");
    assert_eq!(f.row_of("paragraph 5"), row, "{:#?}", f.rows());
}

#[test]
fn the_status_line_says_line_when_the_landing_line_holds_the_snippet_by_chance() {
    let mut f = fixture("plain.txt", "one\ntwo\nthree\nfour\nfive\n");
    f.goto_line(3);
    // "three" is twice in the new text, so it finds nothing by its text,
    // and the old line number lands on a line that holds it.
    f.rewrite("x\ny\nthree\nthree\nz\nw\n");
    let status = f.status();
    assert!(
        status.contains("reloaded; place found by line"),
        "{status:?}"
    );
    assert_eq!(f.info()["cursor"], 3);
}

impl Fixture {
    /// Posts the `doc.reload` the watcher posts (a path, no reply), as
    /// `rewrite` does, but leaves the file as it is.
    fn watcher_reloads(&mut self) {
        self.view
            .sender()
            .send(Event::Command {
                method: "doc.reload".into(),
                params: json!({"path": self.path.to_str().unwrap()}),
                reply: None,
            })
            .unwrap();
        self.view.turn().unwrap();
        self.reloaded.try_recv().expect("the file was reloaded");
    }
}

#[test]
fn an_automatic_reload_of_an_unchanged_file_says_nothing_on_the_status_line() {
    let mut f = fixture("notes.md", &sections(0));
    f.goto_line(3 + 4 * 7);
    f.watcher_reloads();
    let status = f.status();
    assert!(!status.contains("reloaded"), "{status:?}");
}

#[test]
fn an_automatic_reload_of_a_changed_file_says_reloaded() {
    let mut f = fixture("notes.md", &sections(0));
    f.goto_line(3 + 4 * 7);
    std::fs::write(&f.path, sections(10)).unwrap();
    f.watcher_reloads();
    let status = f.status();
    assert!(status.contains("reloaded"), "{status:?}");
}

#[test]
fn a_reload_the_reader_asks_for_on_an_unchanged_file_says_reloaded() {
    let mut f = fixture("notes.md", &sections(0));
    f.goto_line(3 + 4 * 7);
    ok(&mut f.view, "doc.reload", json!({}));
    let status = f.status();
    assert!(status.contains("reloaded"), "{status:?}");
}
