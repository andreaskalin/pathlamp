//! `&` of the less profile, by keys on the virtual client: it asks for a
//! pattern, and Enter shows the lines of the file that match it.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The lines that start with `b` are 3, 6 and 9. No line holds the text
/// `^b`.
const TEXT: &str =
    "alpha\nrhubarb\nbravo\ncharlie\ndelta\nbeta\necho\nfoxtrot\nbanana\ngolf\nhotel\n";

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

/// A viewer on [`TEXT`] with the less profile.
fn viewing() -> (EventLoop, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-less-filter-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("lines.txt");
    std::fs::write(&path, TEXT).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({"name": "less"}));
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
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn key(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The last row of the screen, without the blank column the status
/// line starts with.
fn last_row(view: &mut EventLoop) -> String {
    screen(view).pop().unwrap().trim().to_owned()
}

/// Presses `&` and asserts that it opened a prompt led by `&`.
fn ampersand(view: &mut EventLoop) {
    let fed = key(view, "&");
    assert_eq!(
        last_row(view),
        "&",
        "`&` opens the filter prompt, but gave {fed}"
    );
}

/// The path of the current document and the line the reader is at.
fn at(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

/// What a reader can tell has changed: the document, the line at the
/// top, the history and the screen.
fn state(view: &mut EventLoop) -> (Value, Value, Value, Vec<String>) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let top = ok(view, "view.info", json!({}))["top"].clone();
    let history = ok(view, "nav.history", json!({}))["entries"].clone();
    let mut rows = screen(view);
    // The status line may hold a message.
    rows.pop();
    (location["path"].clone(), top, history, rows)
}

/// The text of the current document, which is a list of results.
fn listed(view: &mut EventLoop) -> Vec<String> {
    let (path, _) = at(view);
    assert!(path.starts_with("results:"), "no list of results: {path}");
    let text = ok(view, "doc.text", json!({}));
    text["text"]
        .as_str()
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn ampersand_opens_the_filter_prompt_with_an_ampersand_before_its_line() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "c h a");
    assert_eq!(last_row(&mut view), "&cha");
}

#[test]
fn a_pattern_and_enter_show_the_lines_that_match() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "h a r enter");
    assert_eq!(listed(&mut view), ["charlie"]);
    let rows = screen(&mut view);
    assert!(rows.iter().any(|row| row.contains("charlie")), "{rows:?}");
    assert!(!rows.iter().any(|row| row.contains("delta")), "{rows:?}");
}

#[test]
fn the_pattern_is_a_regular_expression() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
}

#[test]
fn a_pattern_that_is_not_valid_is_said_and_leaves_the_document() {
    let (mut view, _tmp) = viewing();
    let before = state(&mut view);
    ampersand(&mut view);
    key(&mut view, "(");
    let fed = key(&mut view, "enter");
    let rows = screen(&mut view);
    // The last line of what the engine says of the pattern names the fault.
    assert!(
        rows.iter().any(|row| row.contains("unclosed group")),
        "no message of the fault: {fed} {rows:?}"
    );
    assert_eq!(at(&mut view).0, before.0.as_str().unwrap());
    key(&mut view, "esc");
    assert_eq!(state(&mut view), before);
}

#[test]
fn escape_leaves_the_document_as_it_was() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "j j");
    let before = state(&mut view);
    ampersand(&mut view);
    key(&mut view, "^ b esc");
    assert_ne!(last_row(&mut view), "&^b", "the prompt is closed");
    assert_eq!(state(&mut view), before);
}

#[test]
fn enter_on_an_empty_line_closes_the_prompt_and_leaves_the_document() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "j j");
    let before = state(&mut view);
    ampersand(&mut view);
    let fed = key(&mut view, "enter");
    assert!(fed["dispatched"][0]["error"].is_null(), "{fed}");
    assert_ne!(last_row(&mut view), "&", "the prompt is closed");
    assert_eq!(state(&mut view), before);
}

#[test]
fn the_filter_prompt_recalls_the_pattern_of_the_last_time() {
    let (mut view, _tmp) = viewing();
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    ampersand(&mut view);
    key(&mut view, "up");
    assert_eq!(last_row(&mut view), "&^b");
}

#[test]
fn an_entry_of_the_list_opens_the_file_at_its_line() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    ok(&mut view, "view.cursor", json!({"line": 2}));
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(at(&mut view), (file, 6));
}

#[test]
fn enter_in_a_document_still_goes_a_line_down_and_j_does_in_a_list() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    key(&mut view, "enter");
    assert!(last_row(&mut view).contains(" 2/11 "), "a line down");
    assert_eq!(at(&mut view).0, file);
    ampersand(&mut view);
    key(&mut view, "a enter j");
    assert!(at(&mut view).0.starts_with("results:"));
}

/// The pane's own list is filtered by `f`, not by this prompt.
#[test]
fn with_a_pane_focused_the_lines_of_the_document_are_filtered() {
    let (mut view, _tmp) = viewing();
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    ampersand(&mut view);
    key(&mut view, "^ b enter");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
}
