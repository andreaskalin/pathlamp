//! Shared by the tests of the further rows of a wrapped table row: a CSV
//! file with a record on source lines 3 to 33, the same with a space for
//! each line break in the field, and readers that say what a row shows by
//! the words drawn on it.
//!
//! At 30 columns the record is drawn as
//!
//! ```text
//!  b │ line00 aaaa bbbb cccc
//!    │ w00 line01 aaaa bbbb
//!    │ cccc w01 line02 aaaa
//!    │ bbbb cccc w02 line03
//!    │ aaaa bbbb cccc w03
//!    │ line04 aaaa bbbb cccc
//! ```
//!
//! and so on: every fourth line of the field starts a row, and the others
//! start in the middle of one.
#![allow(dead_code)]

use crate::mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

pub const WIDTH: u16 = 30;
pub const HEIGHT: u16 = 12;
/// The source lines of [`text`].
pub const LINES: usize = 35;

/// The words `line00` to `line29`, each at the start of a line of the
/// field; `end` is on a line of its own.
fn field() -> String {
    let line = |i| format!("line{i:02} aaaa bbbb cccc w{i:02}\n");
    (0..30).map(line).collect::<String>() + "end"
}

/// The file: the record is on lines 3 to 33 of 35.
pub fn text() -> String {
    format!("k,wide\na,first\nb,\"{}\"\nx,y\nz,last\n", field())
}

/// The file with a space for each line break in the field: the record is
/// on line 3 of 5, and every character is at the same offset.
pub fn one_line() -> String {
    text().replace(&field(), &field().replace('\n', " "))
}

/// The field in a table of a markdown document, on line 3 of 5.
pub fn markdown() -> String {
    let field = field().replace('\n', " ");
    format!("| k | wide |\n|--|--|\n| b | {field} |\n| x | y |\n| z | last |\n")
}

/// The source line of the field's `lineNN`.
pub fn line_of(i: usize) -> usize {
    3 + i
}

/// A viewer on `text` saved as `name`, made to wrap its tables.
pub fn wrapped(name: &str, text: &str) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(text, name, WIDTH, HEIGHT);
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    (view, dir)
}

/// A viewer on the record of several source lines.
pub fn viewer() -> (EventLoop, TempDir) {
    wrapped("t.csv", &text())
}

pub fn number(value: &Value) -> usize {
    usize::try_from(value.as_u64().unwrap()).unwrap()
}

/// The layout line the cursor is on.
pub fn index(view: &mut EventLoop) -> usize {
    number(&ok(view, "view.cursor", json!({}))["index"])
}

/// The layout line at the top of the screen.
pub fn top_row(view: &mut EventLoop) -> usize {
    number(&info(view)["top"])
}

/// The cursor's row of the screen, from 0 below the breadcrumbs.
pub fn screen_row(view: &mut EventLoop) -> usize {
    index(view) - top_row(view)
}

/// What the row draws in the table's second column.
pub fn words(row: &str) -> &str {
    row.split_once('│').map_or(row, |(_, cell)| cell).trim()
}

/// What the cursor's row draws in the table's second column.
pub fn cursor_words(view: &mut EventLoop) -> String {
    let at = screen_row(view) + 1;
    words(&screen(view)[at]).to_owned()
}

/// The source line of the first word of the row that draws `words`, a
/// further row of the record of `text`.
pub fn line_drawn(text: &str, words: &str) -> usize {
    let flat = text.replace('\n', " ");
    let at = flat.find(words).unwrap_or_else(|| panic!("{words:?}"));
    assert_eq!(flat.rfind(words), Some(at), "{words:?} is on one row");
    text[..at].matches('\n').count() + 1
}

/// Presses `j` until the cursor's row starts with `word`.
#[track_caller]
pub fn down_to(view: &mut EventLoop, word: &str) {
    for _ in 0..60 {
        if cursor_words(view).starts_with(word) {
            return;
        }
        key(view, "j");
    }
    panic!("no row starts with {word}: {:#?}", screen(view));
}

/// The keys of `keys`, apart by spaces.
pub fn press(view: &mut EventLoop, keys: &str) {
    for notation in keys.split(' ') {
        key(view, notation);
    }
}

/// The source line the status line says the cursor is on.
pub fn status_line(view: &mut EventLoop) -> usize {
    let status = status(view);
    let position = status.split(' ').rev().find(|word| word.contains('/'));
    let line = position.and_then(|at| at.split('/').next()?.parse().ok());
    line.unwrap_or_else(|| panic!("no line in {status:?}"))
}

/// The line and the column the session has the cursor on.
pub fn session_place(view: &mut EventLoop) -> (usize, usize) {
    let at = ok(view, "session.info", json!({}))["location"]["pos"].clone();
    (number(&at["line"]), number(&at["col"]))
}

pub fn path(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    info["path"].as_str().unwrap().to_owned()
}

pub fn resize(view: &mut EventLoop, width: u16) {
    let size = json!({"width": width, "height": HEIGHT});
    ok(view, "view.resize", size);
}

/// Reloads the document with `text` in its file.
pub fn reload(view: &mut EventLoop, text: &str) {
    std::fs::write(path(view), text).unwrap();
    ok(view, "doc.reload", json!({}));
}

/// The cursor's row and what the screen shows but its status line, which
/// has messages.
pub fn shown(view: &mut EventLoop) -> (usize, Vec<String>) {
    let mut rows = screen(view);
    rows.pop();
    (screen_row(view), rows)
}

/// Jumps to the first line, so that the place shown is left.
pub fn jump_away(view: &mut EventLoop) {
    let path = path(view);
    ok(view, "nav.goto", json!({"path": path, "line": 1}));
}
