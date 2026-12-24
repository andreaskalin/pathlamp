//! Shared by the tests of the pattern a `/` or `?` prompt takes
//! (search-takes-a-pattern): a document with text that a regular
//! expression and the same text read as it stands tell apart.
#![allow(dead_code)]

pub use crate::mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

pub const PROFILES: [&str; 3] = ["vi", "less", "emacs"];

/// Forty lines `row N`; the ones with something more are listed here.
/// `foo` is on lines 12, 16, 20, 24, 33 and 35.
pub fn text() -> String {
    (1..=40)
        .map(|n| match n {
            6 => "row 6 aXb\n".to_owned(),
            9 => "row 9 a.b\n".to_owned(),
            12 => "row 12 fooXbar\n".to_owned(),
            16 => "row 16 foo.bar\n".to_owned(),
            20 => "foo starts row 20\n".to_owned(),
            24 => "row 24 ends with foo\n".to_owned(),
            28 => "row 28 cat\n".to_owned(),
            29 => "row 29 cut\n".to_owned(),
            30 => "row 30 cot\n".to_owned(),
            33 => "row 33 foob\n".to_owned(),
            35 => "row 35 call foo(x)\n".to_owned(),
            37 => "row 37 NEEDLE\n".to_owned(),
            38 => "row 38 needle\n".to_owned(),
            _ => format!("row {n}\n"),
        })
        .collect()
}

/// A viewer on [`text`] with the cursor on line 1.
pub fn viewer() -> (EventLoop, TempDir) {
    selecting_wide(&text(), "a.txt")
}

pub fn go(view: &mut EventLoop, line: usize) {
    ok(view, "view.cursor", json!({ "line": line }));
}

/// The line of the session's cursor.
pub fn line(view: &mut EventLoop) -> u64 {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

/// The lines of the highlighted matches, one for each match.
pub fn matched(view: &mut EventLoop) -> Vec<u64> {
    ok(view, "search.matches", json!({}))["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|found| found["range"]["start"]["line"].as_u64().unwrap())
        .collect()
}

pub fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// Types `text` one key at a time.
pub fn typed(view: &mut EventLoop, text: &str) {
    for c in text.chars() {
        match c {
            ' ' => key(view, "space"),
            _ => key(view, &c.to_string()),
        }
    }
}

pub fn open(view: &mut EventLoop, direction: &str) {
    ok(
        view,
        "prompt.open",
        json!({ "kind": "search", "direction": direction }),
    );
}

/// Whether no prompt is open. One that is open is given up.
pub fn prompt_is_closed(view: &mut EventLoop) -> bool {
    dispatch(view, "prompt.abort", json!({})).is_err()
}

pub fn history_len(view: &mut EventLoop) -> usize {
    ok(view, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .len()
}

pub fn row_is_highlighted(view: &mut EventLoop, row: &str, skip: usize) -> bool {
    let cell = cell_of(view, row, skip);
    highlighted(view, cell)
}
