//! A selection in a formatted view (code 6, format-copy-source), copied
//! with `sel.yank` through the dispatcher.
//!
//! `clip.copy` lives in the `pathlamp` binary crate, so these sessions
//! register a stand-in under the same name that records the `text` it is
//! given. What was handed to `clip.copy` is what the stand-in recorded.

use std::cell::RefCell;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
    truncated: bool,
}

/// A stand-in for the `clip.copy` of the `pathlamp` crate.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Sent {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

/// The last text `clip.copy` was given.
fn copied() -> String {
    COPIED.with(|copied| copied.borrow().last().cloned().expect("nothing was copied"))
}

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

/// A viewer 80 columns by 24 rows on `text` saved as `name`, formatted.
fn formatted(name: &str, text: &str) -> (EventLoop, tempfile::TempDir) {
    COPIED.with(|copied| copied.borrow_mut().clear());
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-format-copy-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join(name);
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register, stand_in_clip_copy]);
    let size = Size {
        width: 80,
        height: 24,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(
        &mut view,
        "config.set",
        json!({"name": "format.auto", "value": "never"}),
    );
    ok(&mut view, "view.format", json!({"enabled": true}));
    (view, tmp)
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
    dispatch(view, method, params).unwrap()
}

fn option(view: &mut EventLoop, copy: &str) {
    ok(
        view,
        "config.set",
        json!({"name": "format.copy", "value": copy}),
    );
}

fn select(view: &mut EventLoop, start: usize, end: usize) {
    ok(
        view,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
}

fn yank(view: &mut EventLoop, target: &str) -> Value {
    ok(view, "sel.yank", json!({"target": target}))
}

/// What `doc.text` returns for the byte range of the open document.
fn doc_text(view: &mut EventLoop, start: usize, end: usize) -> String {
    ok(
        view,
        "doc.text",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    )["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

// Acceptance criterion 3, written first: a copy is sanitised as `doc.text`
// sanitises, whichever text the option says to copy.

/// A bidi override, a C1 control and DEL, each inside a string: valid JSON,
/// and what a shell must never receive as it is.
const HOSTILE: &str = "{\"k\":\"a\u{202e}b\u{85}c\u{7f}d\",\"n\":1}";

#[test]
fn a_shown_copy_replaces_bidi_c1_and_del_in_a_string_as_doc_text_does() {
    let (mut view, _tmp) = formatted("data.json", HOSTILE);
    option(&mut view, "shown");
    select(&mut view, 0, HOSTILE.len());
    yank(&mut view, "selection");
    assert_eq!(
        copied(),
        "{\n  \"k\": \"a\u{fffd}b\u{fffd}c^?d\",\n  \"n\": 1\n}"
    );
}

#[test]
fn a_source_copy_replaces_bidi_c1_and_del_in_a_string_as_doc_text_does() {
    let (mut view, _tmp) = formatted("data.json", HOSTILE);
    option(&mut view, "source");
    select(&mut view, 0, HOSTILE.len());
    yank(&mut view, "selection");
    assert_eq!(copied(), "{\"k\":\"a\u{fffd}b\u{fffd}c^?d\",\"n\":1}");
    assert_eq!(copied(), doc_text(&mut view, 0, HOSTILE.len()));
}

/// A JSON Lines line that is not a value is shown as it is, escape
/// character and all.
const LINES: &str = "{\"a\":1}\nnot json \u{1b}[31m red \u{202e}\n";

#[test]
fn a_shown_copy_of_a_line_that_is_not_data_replaces_its_escape_as_doc_text_does() {
    let (mut view, _tmp) = formatted("log.jsonl", LINES);
    option(&mut view, "shown");
    select(&mut view, 0, LINES.len() - 1);
    yank(&mut view, "selection");
    let text = copied();
    assert_eq!(text, "{\n  \"a\": 1\n}\nnot json ^[[31m red \u{fffd}");
    assert!(!text.contains('\u{1b}'));
}

#[test]
fn a_source_copy_of_a_line_that_is_not_data_replaces_its_escape_as_doc_text_does() {
    let (mut view, _tmp) = formatted("log.jsonl", LINES);
    option(&mut view, "source");
    select(&mut view, 0, LINES.len() - 1);
    yank(&mut view, "selection");
    assert_eq!(copied(), doc_text(&mut view, 0, LINES.len() - 1));
    assert_eq!(copied(), "{\"a\":1}\nnot json ^[[31m red \u{fffd}");
}

// The selection over rows, and the rows themselves.

/// One line; formatted it is `{`, `"a": [`, `1,`, `2,`, `3,`, `4`, `],`,
/// `"b": "x"` and `}`.
const SMALL: &str = "{\"a\":[1,2,3,4],\"b\":\"x\"}\n";

fn at(needle: &str) -> usize {
    SMALL.find(needle).unwrap()
}

/// Puts the cursor on the row that shows the byte at `offset`.
fn cursor_at(view: &mut EventLoop, offset: usize) {
    ok(view, "view.cursor", json!({"line": 1, "col": offset + 1}));
}

fn sel_get(view: &mut EventLoop) -> Value {
    ok(view, "sel.get", json!({}))
}

#[test]
fn a_source_copy_of_a_selection_over_rows_is_the_files_text_of_the_range() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "source");
    let (start, end) = (at("\"a\""), at("\"b\""));
    select(&mut view, start, end);
    yank(&mut view, "selection");
    assert_eq!(copied(), "\"a\":[1,2,3,4],");
    assert_eq!(copied(), doc_text(&mut view, start, end));
}

#[test]
fn a_shown_copy_of_a_selection_over_rows_is_the_rows_indented_one_per_line() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "shown");
    select(&mut view, at("\"a\""), at("\"b\""));
    yank(&mut view, "selection");
    assert_eq!(copied(), "  \"a\": [\n    1,\n    2,\n    3,\n    4\n  ],");
}

#[test]
fn a_shown_copy_of_the_whole_value_is_the_formatted_text() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "shown");
    select(&mut view, 0, SMALL.len() - 1);
    yank(&mut view, "selection");
    let text = copied();
    assert_eq!(
        text,
        "{\n  \"a\": [\n    1,\n    2,\n    3,\n    4\n  ],\n  \"b\": \"x\"\n}"
    );
    let back: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(back, serde_json::from_str::<Value>(SMALL).unwrap());
}

#[test]
fn sel_get_returns_the_source_range_and_the_files_text_with_either_option() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    select(&mut view, at("\"a\""), at("\"b\""));
    option(&mut view, "source");
    let with_source = sel_get(&mut view);
    option(&mut view, "shown");
    let with_shown = sel_get(&mut view);
    assert_eq!(with_source, with_shown);
    assert_eq!(with_shown["text"], json!("\"a\":[1,2,3,4],"));
    assert_eq!(
        with_shown["range"]["start"]["offset"],
        json!(at("\"a\"")),
        "{with_shown}"
    );
}

#[test]
fn yanking_the_line_in_a_formatted_view_copies_the_cursors_row() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "source");
    cursor_at(&mut view, at("2"));
    yank(&mut view, "line");
    assert_eq!(copied(), "2,");
}

#[test]
fn yanking_the_line_in_a_formatted_view_copies_the_row_as_shown_with_shown() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "shown");
    cursor_at(&mut view, at("2"));
    yank(&mut view, "line");
    assert_eq!(copied(), "    2,");
}

#[test]
fn yanking_the_line_of_the_same_file_unformatted_copies_the_source_line() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    ok(&mut view, "view.format", json!({"enabled": false}));
    yank(&mut view, "line");
    assert_eq!(copied(), SMALL.trim_end());
}

#[test]
fn a_line_mode_selection_of_three_rows_copies_those_rows_and_no_others() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "shown");
    cursor_at(&mut view, at("1"));
    ok(&mut view, "sel.start", json!({"mode": "line"}));
    ok(&mut view, "keys.feed", json!({"keys": "j"}));
    ok(&mut view, "keys.feed", json!({"keys": "j"}));
    yank(&mut view, "selection");
    assert_eq!(copied(), "    1,\n    2,\n    3,");
}

#[test]
fn a_line_mode_selection_of_three_rows_is_their_source_with_the_source_option() {
    let (mut view, _tmp) = formatted("data.json", SMALL);
    option(&mut view, "source");
    cursor_at(&mut view, at("1"));
    ok(&mut view, "sel.start", json!({"mode": "line"}));
    ok(&mut view, "keys.feed", json!({"keys": "j"}));
    ok(&mut view, "keys.feed", json!({"keys": "j"}));
    yank(&mut view, "selection");
    assert_eq!(copied(), "1,2,3,");
}
