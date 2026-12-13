//! Shared by the tests of the column cursor's motions: the seven
//! targets of `view.goto` that move it (`char`, `word`, `word_end`,
//! `line_start`, `line_end`, `find`, `till`), driven through the
//! dispatcher, and the readers for where the cursor stands.
//!
//! A position is `(line, col)` as `view.cursor` reports it with the
//! column on: the source line from 1 and the column in characters of
//! it from 1. Cells are 1-based `(column, row)`; document rows are 2 to
//! height - 1.
#![allow(dead_code)]

use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

use crate::mouse_select_common::*;

pub type Pos = (usize, usize);

pub fn num(value: &Value, key: &str) -> usize {
    usize::try_from(
        value[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key} in {value}")),
    )
    .unwrap()
}

/// `(line, col)` of a `view.cursor` or `view.column` result.
pub fn pos(value: &Value) -> Pos {
    (num(value, "line"), num(value, "col"))
}

/// `view.cursor` with nothing to say: where the cursor stands.
pub fn report(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

pub fn here(view: &mut EventLoop) -> Pos {
    pos(&report(view))
}

/// Puts the column cursor on character `col` of source line `line`.
pub fn place(view: &mut EventLoop, line: usize, col: usize) -> Pos {
    pos(&ok(
        view,
        "view.cursor",
        json!({ "line": line, "col": col }),
    ))
}

pub fn column_on(view: &mut EventLoop) {
    ok(view, "view.column", json!({ "enabled": true }));
}

pub fn column_off(view: &mut EventLoop) {
    ok(view, "view.column", json!({ "enabled": false }));
}

/// `view.goto target=<target> direction=<dir> count=<count>` and where
/// the cursor stands afterwards.
pub fn go(view: &mut EventLoop, target: &str, dir: &str, count: i64) -> Pos {
    ok(
        view,
        "view.goto",
        json!({ "target": target, "direction": dir, "count": count }),
    );
    here(view)
}

pub fn next(view: &mut EventLoop, target: &str) -> Pos {
    go(view, target, "next", 1)
}

pub fn prev(view: &mut EventLoop, target: &str) -> Pos {
    go(view, target, "prev", 1)
}

/// `view.goto target=line_start|line_end`, and where the cursor stands.
pub fn edge(view: &mut EventLoop, target: &str) -> Pos {
    ok(view, "view.goto", json!({ "target": target }));
    here(view)
}

/// `view.goto target=find|till value=<ch> direction=<dir> count=<count>`
/// and where the cursor stands afterwards.
pub fn seek(view: &mut EventLoop, target: &str, ch: &str, dir: &str, count: i64) -> Pos {
    ok(
        view,
        "view.goto",
        json!({ "target": target, "value": ch, "direction": dir, "count": count }),
    );
    here(view)
}

pub fn down(view: &mut EventLoop) {
    ok(view, "view.scroll", json!({ "unit": "line", "count": 1 }));
}

pub fn up(view: &mut EventLoop) {
    ok(view, "view.scroll", json!({ "unit": "line", "count": -1 }));
}

/// The byte offset at which source line `line` (from 1) starts.
pub fn line_start(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum()
}

/// The offset of the `col`th character (from 1) of source line `line`.
pub fn offset_of(text: &str, line: usize, col: usize) -> usize {
    let start = line_start(text, line);
    start
        + text[start..]
            .char_indices()
            .nth(col - 1)
            .map(|(i, _)| i)
            .unwrap()
}

/// Walks `target` `dir` one step at a time from where the cursor is and
/// returns every position reached, up to and including `steps` steps.
pub fn walk(view: &mut EventLoop, target: &str, dir: &str, steps: usize) -> Vec<Pos> {
    (0..steps).map(|_| go(view, target, dir, 1)).collect()
}

/// An error result of the dispatcher is `1002` `view.no_column`.
pub fn is_no_column(error: &Value) -> bool {
    error["code"] == 1002 && error["data"]["kind"] == "view.no_column"
}
