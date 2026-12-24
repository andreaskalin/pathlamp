//! Shared by the tests of a resize and then a reload while a search is
//! typed (typed-place-after-resize, release 2): the fixture and what a
//! test compares.
#![allow(dead_code)]

use crate::column_motions_common::*;
use crate::mouse_select_common::*;
use crate::reload_while_typing_common::{reload, type_keys};
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Sixty lines: every third one long (two rows at 80 columns), some
/// empty, the rest `short N`.
pub fn text() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            1 if n % 5 == 0 => "\n".to_owned(),
            _ => format!("short {n}\n"),
        })
        .collect()
}

/// [`text`] with line `n` in capitals: as long as before, so it has the
/// same rows.
pub fn changed(n: usize) -> String {
    text()
        .split_inclusive('\n')
        .enumerate()
        .map(|(at, line)| {
            if at + 1 == n {
                line.to_uppercase()
            } else {
                line.to_owned()
            }
        })
        .collect()
}

/// Where the reader stands when `/` is pressed.
#[derive(Clone, Copy, Debug)]
pub enum From {
    /// In the cursor mode, on this line and column, and the view
    /// scrolled by this many rows after.
    Cursor(usize, usize, i64),
    /// With the cursor mode off, scrolled down this many rows.
    Scrolled(i64),
}

/// A viewer `size` cells large with `pattern` typed in the search prompt.
pub fn typing(size: (u16, u16), from: From, pattern: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = selecting(&text(), "a.txt", size.0, size.1);
    let scroll = |view: &mut EventLoop, count: i64| {
        if count != 0 {
            let params = json!({ "unit": "line", "count": count });
            ok(view, "view.scroll", params);
        }
    };
    match from {
        From::Cursor(line, col, count) => {
            column_on(&mut view);
            place(&mut view, line, col);
            scroll(&mut view, count);
        }
        From::Scrolled(count) => scroll(&mut view, count),
    }
    key(&mut view, "/");
    type_keys(&mut view, pattern);
    (view, tmp)
}

pub fn resize(view: &mut EventLoop, (width, height): (u16, u16)) {
    let size = json!({ "width": width, "height": height });
    ok(view, "view.resize", size);
}

/// What stays over the reload: the cursor, the top and the rows of the
/// document, in small letters ([`changed`] makes capitals). The last row
/// of the document is left out, where the message `reloaded` is.
#[derive(Debug, PartialEq)]
pub struct Screen {
    pub at: Value,
    pub top: u64,
    pub rows: Vec<String>,
}

pub fn screen(view: &mut EventLoop) -> Screen {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    let mut rows: Vec<String> = serde_json::from_value(lines).unwrap();
    rows.truncate(rows.len() - 2);
    rows.remove(0);
    Screen {
        at: report(view),
        top: top(view),
        rows: rows.iter().map(|row| row.to_lowercase()).collect(),
    }
}

/// The view's line (and column, in the cursor mode) and the session's.
pub fn places(view: &mut EventLoop) -> (Value, Value) {
    let at = report(view);
    let session = ok(view, "session.info", json!({}))["location"]["pos"].clone();
    let mut here = json!({ "line": at["line"] });
    let mut there = json!({ "line": session["line"] });
    if at.get("col").is_some() {
        here["col"] = at["col"].clone();
        there["col"] = session["col"].clone();
    }
    (here, there)
}

/// `pattern` typed, the screen resized through `sizes`, line `line` of
/// the text changed and reloaded: the screen is the one there was before
/// the reload, with the match on it, and after Escape the view and the
/// session are at one place.
pub fn stays(size: (u16, u16), from: From, pattern: &str, sizes: &[(u16, u16)], line: usize) {
    let (mut view, _tmp) = typing(size, from, pattern);
    for &size in sizes {
        resize(&mut view, size);
    }
    let before = screen(&mut view);
    assert!(
        before.rows.iter().any(|row| row.contains(pattern)),
        "the fixture: the match is on the screen: {before:?}"
    );
    reload(&mut view, &changed(line));
    assert_eq!(screen(&mut view), before, "the screen stays");
    key(&mut view, "esc");
    let (view_at, session_at) = places(&mut view);
    assert_eq!(view_at, session_at, "the view and the session after Escape");
}
