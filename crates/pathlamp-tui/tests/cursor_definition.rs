//! The column cursor is the session's cursor: with it on, the client
//! reports the character it stands on (`nav.update offset=`), so
//! `sym.definition` with no parameters reads the name under it. With it
//! off the client reports the line, as it always did.

mod token_colours_common;

use std::sync::{Mutex, mpsc};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::ColorDepth;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use token_colours_common::{SIZE, caps};

const MAIN_RS: &str = "\
fn helper() {}

fn main() {
    helper();
}
";

/// A viewer on `main.rs` of a project of its own, with the symbols of
/// the file extracted and no cache directory.
fn viewing() -> (EventLoop, tempfile::TempDir) {
    viewing_sized(SIZE)
}

/// [`viewing`] with a status line that holds a message whole.
fn viewing_wide() -> (EventLoop, tempfile::TempDir) {
    viewing_sized(Size {
        width: 240,
        height: 14,
    })
}

fn viewing_sized(size: Size) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-cursor-definition-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let file = dir.canonicalize().unwrap().join("main.rs");
    std::fs::write(&file, MAIN_RS).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(ColorDepth::Rgb)), size);
    view.open(file.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    // The highlighting job of the file brings its symbols.
    loop {
        let jobs = ok(&mut view, "job.list", json!({}));
        let highlighting: Vec<&Value> = jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "doc.highlight")
            .collect();
        if !highlighting.is_empty() && highlighting.iter().all(|job| job["state"] != "running") {
            return (view, tmp);
        }
        std::thread::yield_now();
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

/// Turns the column cursor on and puts it on character `col` of `line`.
fn cursor_on(view: &mut EventLoop, line: usize, col: usize) {
    ok(view, "view.column", json!({"enabled": true}));
    ok(view, "view.cursor", json!({"line": line, "col": col}));
}

/// The line and column of the session's cursor.
fn session_cursor(view: &mut EventLoop) -> (u64, u64) {
    let pos = &ok(view, "session.info", json!({}))["location"]["pos"];
    (pos["line"].as_u64().unwrap(), pos["col"].as_u64().unwrap())
}

fn kind_of(error: &Value) -> (i64, &str) {
    (
        error["code"].as_i64().unwrap(),
        error["data"]["kind"].as_str().unwrap(),
    )
}

#[test]
fn with_the_column_cursor_on_a_call_the_definition_of_that_name_is_followed() {
    let (mut view, _tmp) = viewing();
    cursor_on(&mut view, 4, 7);
    let result = ok(&mut view, "sym.definition", json!({}));
    assert_eq!(result["name"], "helper");
    assert_eq!(result["followed"], true);
    assert_eq!(session_cursor(&mut view), (1, 4));
}

#[test]
fn with_the_column_cursor_on_the_last_letter_of_the_name_it_is_still_that_name() {
    let (mut view, _tmp) = viewing();
    cursor_on(&mut view, 4, 10);
    assert_eq!(ok(&mut view, "sym.definition", json!({}))["name"], "helper");
}

#[test]
fn with_the_column_cursor_on_indentation_or_a_bracket_there_is_no_identifier() {
    for col in [2, 11] {
        let (mut view, _tmp) = viewing();
        cursor_on(&mut view, 4, col);
        let error = dispatch(&mut view, "sym.definition", json!({})).unwrap_err();
        assert_eq!(kind_of(&error), (1002, "sym.no_identifier"), "column {col}");
    }
}

#[test]
fn with_the_column_cursor_off_the_first_column_of_the_line_is_read_as_before() {
    let (mut view, _tmp) = viewing();
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 4}),
    );
    assert_eq!(session_cursor(&mut view), (4, 1));
    let error = dispatch(&mut view, "sym.definition", json!({})).unwrap_err();
    assert_eq!(kind_of(&error), (1002, "sym.no_identifier"));
}

/// The place in the line holds until the cursor leaves the line.
#[test]
fn the_name_the_cursor_mode_was_left_on_is_read_until_the_cursor_leaves_the_line() {
    let (mut view, _tmp) = viewing();
    cursor_on(&mut view, 4, 7);
    ok(&mut view, "view.column", json!({"enabled": false}));
    assert_eq!(session_cursor(&mut view), (4, 7));
    let result = ok(&mut view, "sym.definition", json!({}));
    assert_eq!(result["name"], "helper");

    let (mut view, _tmp) = viewing();
    cursor_on(&mut view, 4, 7);
    ok(&mut view, "view.column", json!({"enabled": false}));
    for line in [3, 4] {
        ok(
            &mut view,
            "view.goto",
            json!({"target": "line", "value": line}),
        );
    }
    assert_eq!(session_cursor(&mut view), (4, 1));
}

#[test]
fn moving_the_column_cursor_along_a_line_moves_the_sessions_cursor() {
    let (mut view, _tmp) = viewing();
    cursor_on(&mut view, 4, 7);
    assert_eq!(session_cursor(&mut view), (4, 7));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "char", "direction": "next"}),
    );
    assert_eq!(session_cursor(&mut view), (4, 8));
    ok(&mut view, "view.goto", json!({"target": "line_start"}));
    assert_eq!(session_cursor(&mut view), (4, 1));
}

/// Types `g d` as a terminal delivers it, so that the message line is
/// reported on, and returns the status line.
fn go_to_definition(view: &mut EventLoop) -> String {
    for notation in ["g", "d"] {
        view.sender()
            .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
            .unwrap();
        view.turn().unwrap();
    }
    // Asked of the session, not through the loop: a turn would take in
    // the end of the index job, if it has come, and its message.
    let rendered = view
        .session_mut()
        .dispatch("view.render", json!({}))
        .unwrap();
    let rows = rendered["lines"].as_array().unwrap();
    rows.last().unwrap().as_str().unwrap().to_owned()
}

#[test]
fn a_definition_followed_before_the_project_is_indexed_says_there_may_be_more() {
    let (mut view, _tmp) = viewing_wide();
    cursor_on(&mut view, 4, 7);
    // The index waits at a gate, so that it cannot have finished when
    // the message line is looked at. The gate also opens when its
    // sender is dropped, so a failing test leaves no worker waiting.
    let (gate, gated) = mpsc::channel::<()>();
    let gated = Mutex::new(gated);
    view.session_mut().hold_indexing(move || {
        let _ = gated.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    let status = go_to_definition(&mut view);
    drop(gate);
    assert_eq!(session_cursor(&mut view).0, 1);
    assert!(
        status.contains("not indexed yet: there may be more definitions"),
        "{status}"
    );
}

#[test]
fn with_the_column_cursor_off_no_identifier_says_to_use_the_cursor_mode() {
    let (mut view, _tmp) = viewing_wide();
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 4}),
    );
    let status = go_to_definition(&mut view);
    assert!(
        status.contains("no identifier at the line's start: use the cursor mode"),
        "{status}"
    );
}

#[test]
fn with_the_column_cursor_on_no_identifier_is_the_commands_own_message() {
    let (mut view, _tmp) = viewing_wide();
    cursor_on(&mut view, 4, 2);
    let status = go_to_definition(&mut view);
    assert!(status.contains("no identifier at the position"), "{status}");
    assert!(!status.contains("cursor mode"), "{status}");
}
