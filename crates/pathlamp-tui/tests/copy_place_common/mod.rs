//! Shared by the tests of where a copy leaves the reader (panes-keep-match,
//! release 2).
#![allow(dead_code)]

use crate::mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

pub const WORDS: &str = "alpha beta gamma delta\none two three\nlast words\n";

/// The ways to copy the selection.
pub type Copy = (&'static str, fn(&mut EventLoop));

pub const COPIES: [Copy; 2] = [
    ("y", |view| key(view, "y")),
    ("sel.yank", |view| {
        ok(view, "sel.yank", json!({ "target": "selection" }));
    }),
];

/// Sixty lines, `row 1` to `row 60`, each with more words.
pub fn many_lines() -> String {
    (1..=60).map(|n| format!("row {n} and words\n")).collect()
}

pub fn offset_of(text: &str, name: &str) -> usize {
    text.find(name).expect("the name")
}

/// Turns the cursor mode on at `name`.
pub fn at(view: &mut EventLoop, text: &str, name: &str) {
    let before = &text[..offset_of(text, name)];
    let line = before.matches('\n').count() + 1;
    let col = before.len() - before.rfind('\n').map_or(0, |end| end + 1) + 1;
    ok(view, "view.cursor", json!({ "line": line, "col": col }));
}

pub fn presses_of(view: &mut EventLoop, keys: &[&str]) {
    for name in keys {
        key(view, name);
    }
}
