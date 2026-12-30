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
fn enter_on_an_empty_line_with_no_filter_closes_the_prompt_and_leaves_the_document() {
    let (mut view, _tmp) = viewing();
    key(&mut view, "j j");
    let before = state(&mut view);
    ampersand(&mut view);
    let fed = key(&mut view, "enter");
    assert!(fed["dispatched"][0]["error"].is_null(), "{fed}");
    assert_ne!(last_row(&mut view), "&", "the prompt is closed");
    assert_eq!(state(&mut view), before);
}

/// `&` and the keys of `pattern`, then Enter.
fn filter(view: &mut EventLoop, pattern: &str) {
    ampersand(view);
    if !pattern.is_empty() {
        key(view, pattern);
    }
    key(view, "enter");
}

/// The source line of the cursor.
fn cursor_line(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["line"].as_u64().unwrap()
}

/// Asserts that the whole of `file` is shown, at `line` of it.
fn assert_unfiltered(view: &mut EventLoop, file: &str, line: u64) {
    assert_eq!(at(view).0, file);
    assert_eq!(cursor_line(view), line);
    let text = TEXT
        .lines()
        .nth(usize::try_from(line).unwrap() - 1)
        .unwrap();
    let rows = screen(view);
    assert!(rows.iter().any(|row| row.contains(text)), "{rows:?}");
    // A line that no filter here kept: its neighbour in the file.
    let near = TEXT.lines().nth(usize::try_from(line).unwrap()).unwrap();
    assert!(rows.iter().any(|row| row.contains(near)), "{rows:?}");
}

#[test]
fn an_empty_line_on_a_filtered_list_shows_the_file_at_the_line_of_the_cursor() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j");
    filter(&mut view, "");
    assert_unfiltered(&mut view, &file, 6);
    assert_ne!(last_row(&mut view), "&", "the prompt is closed");
}

#[test]
fn back_from_the_unfiltered_file_is_the_list_at_the_same_line() {
    let (mut view, _tmp) = viewing();
    filter(&mut view, "^ b");
    key(&mut view, "j");
    filter(&mut view, "");
    key(&mut view, "left");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
    assert_eq!(cursor_line(&mut view), 2);
}

/// An empty line of the file is an entry with no text, and a link all the
/// same.
#[test]
fn an_empty_entry_leads_to_its_line_too() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    std::fs::write(&file, "one\n\ntwo\n\nthree\n").unwrap();
    ok(&mut view, "doc.reload", json!({"path": file}));
    filter(&mut view, "^ $");
    key(&mut view, "j");
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
    assert_eq!(cursor_line(&mut view), 4);
}

#[test]
fn an_empty_line_takes_off_two_and_three_filters_at_once() {
    for patterns in [&["a", "b"][..], &["a", "b", "t a"]] {
        let (mut view, _tmp) = viewing();
        let (file, _) = at(&mut view);
        for pattern in patterns {
            filter(&mut view, pattern);
        }
        if patterns.len() == 2 {
            assert_eq!(listed(&mut view), ["rhubarb", "bravo", "beta", "banana"]);
            key(&mut view, "j j");
        } else {
            assert_eq!(listed(&mut view), ["beta"]);
        }
        filter(&mut view, "");
        assert_unfiltered(&mut view, &file, 6);
    }
}

#[test]
fn an_entry_of_a_filtered_filtered_list_opens_the_file_at_its_line() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "a");
    filter(&mut view, "^ b");
    assert_eq!(listed(&mut view), ["bravo", "beta", "banana"]);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(at(&mut view), (file, 9));
}

#[test]
fn an_empty_line_on_a_list_with_no_match_shows_the_file() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "a");
    filter(&mut view, "z z z");
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
}

#[test]
fn a_file_closed_meanwhile_is_opened_again() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j");
    ok(&mut view, "doc.close", json!({"path": file}));
    filter(&mut view, "");
    assert_unfiltered(&mut view, &file, 6);
}

#[test]
fn a_file_cut_short_meanwhile_is_shown_all_the_same() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    key(&mut view, "j j");
    std::fs::write(&file, "alpha\nrhubarb\n").unwrap();
    ok(&mut view, "doc.reload", json!({"path": file}));
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
}

#[test]
fn with_a_pane_focused_an_empty_line_shows_the_file_too() {
    let (mut view, _tmp) = viewing();
    let (file, _) = at(&mut view);
    filter(&mut view, "^ b");
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    filter(&mut view, "");
    assert_eq!(at(&mut view).0, file);
}

#[test]
fn escape_on_a_filtered_list_leaves_it() {
    let (mut view, _tmp) = viewing();
    filter(&mut view, "^ b");
    key(&mut view, "j");
    let before = state(&mut view);
    ampersand(&mut view);
    key(&mut view, "esc");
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
