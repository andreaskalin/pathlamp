//! Shared by the tests of a list's empty entries: a results document of
//! `search.filter_lines` over a file with empty lines in it, and readers
//! for where a follow went and how a row is drawn.
//!
//! [`TEXT`] is filtered to the lines that are empty or lower-case words,
//! so an entry's number is not its line. The first and the last entry
//! are empty, two empty ones are beside each other, and empty ones and
//! others take turns.
#![allow(dead_code)]

pub use crate::mouse_select_common::*;
use pathlamp_theme::{Style, Underline};
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

pub const TEXT: &str = "\n1 2\nalpha\n\n3 4\n\nbeta\n\n";

/// The line of the file each entry of [`TEXT`]'s list is of.
pub const LINES: [u64; 6] = [1, 3, 4, 6, 7, 8];

/// The entries that are empty, from 1.
pub const EMPTY: [usize; 4] = [1, 3, 4, 6];

pub const WIDTH: u16 = 40;
pub const HEIGHT: u16 = 14;

pub const FILTER: &str = "^[a-z]*$";

/// A viewer on the list of the lines of `text` that `pattern` matches,
/// the file being `lines.txt`.
pub fn filtered(text: &str, pattern: &str, width: u16, height: u16) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(text, "lines.txt", width, height);
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": pattern, "mode": "regex" }),
    );
    view.draw().unwrap();
    (view, dir)
}

/// The list of [`TEXT`].
pub fn list() -> (EventLoop, TempDir) {
    filtered(TEXT, FILTER, WIDTH, HEIGHT)
}

/// The 1-based screen row of entry `entry` of an unwrapped list shown
/// from its top: the breadcrumbs are on row 1.
pub fn row_of(entry: usize) -> u16 {
    u16::try_from(entry + 1).unwrap()
}

/// The document and line the session is at: a file by its name, a list
/// as `results` (its path ends in the name of the file it lists).
pub fn at(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let path = location["path"].as_str().unwrap();
    let name = if path.starts_with("results:") {
        "results"
    } else {
        path.rsplit('/').next().unwrap()
    };
    (name.to_owned(), location["pos"]["line"].as_u64().unwrap())
}

pub fn in_file(line: u64) -> (String, u64) {
    ("lines.txt".to_owned(), line)
}

/// Puts the cursor on entry `entry`.
pub fn go(view: &mut EventLoop, entry: usize) {
    ok(view, "view.cursor", json!({ "line": entry }));
}

/// Moves the link focus one link on (`next`) or back (`prev`).
pub fn step(view: &mut EventLoop, direction: &str) {
    ok(
        view,
        "view.goto",
        json!({ "target": "link", "direction": direction }),
    );
}

/// The line of the file the focused link leads to, as `sel.yank
/// target=link` copies it; `None` when no link is focused.
pub fn yanked_line(view: &mut EventLoop) -> Option<u64> {
    dispatch(view, "sel.yank", json!({ "target": "link" })).ok()?;
    let target = copied().pop().unwrap();
    let (path, line) = target.rsplit_once(':').unwrap();
    assert!(path.ends_with("/lines.txt"), "{target}");
    Some(line.parse().unwrap())
}

/// The style of the cell at the 1-based (`col`, `row`), as drawn now.
pub fn style(view: &mut EventLoop, col: u16, row: u16) -> Style {
    view.draw().unwrap();
    view.front_end().style_at(col - 1, row - 1).unwrap()
}

pub fn reversed(style: Style) -> bool {
    style.reverse
}

pub fn underlined(style: Style) -> bool {
    style.underline != Underline::None
}

/// The columns of screen row `row`, 1-based, that are drawn reversed.
pub fn reversed_on(view: &mut EventLoop, row: u16, width: u16) -> Vec<u16> {
    (1..=width)
        .filter(|&col| reversed(style(view, col, row)))
        .collect()
}
