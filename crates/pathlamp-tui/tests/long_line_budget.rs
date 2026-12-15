//! A very long line does not stall the viewer (release 2,
//! long-line-layout-cost): on a file of one line of 16 MiB, the turn
//! that opens it wrapped, the turns that turn wrapping off and on
//! again, a page scroll, going to the end (`G`) and back to the top each
//! stay within the budget, as `format_budget.rs` bounds a turn. The same
//! for the open, the wrap turns and a page scroll on a line whose every
//! piece has text that is not ASCII, which is measured by laying out,
//! not from its bytes.
//!
//! The viewer lays out and measures the pieces of the line near the
//! screen (`pathlamp_layout::Pieces`), not the line. The files are made
//! in a temporary directory, not kept in the repository.

mod mouse_common;

use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The bound on one turn, in a debug build on a loaded machine and in a
/// release build.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(400)
} else {
    Duration::from_millis(100)
};

const SIZE: Size = Size {
    width: 100,
    height: 30,
};

const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// The length of the line, in bytes.
const LINE: usize = 16 * 1024 * 1024;

/// One line of `LINE` bytes or a little more, `pattern` repeated, and a
/// line break.
fn one_line(pattern: &str) -> String {
    let mut text = pattern.repeat(LINE / pattern.len() + 1);
    text.push('\n');
    text
}

/// A viewer on `text` saved as `name`, and how long the open and the
/// first frame took.
fn opened(name: &str, text: &str) -> (EventLoop, tempfile::TempDir, Duration) {
    let (dir, path) = file(name, text);
    let session = pathlamp_core::Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    let started = Instant::now();
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    let took = started.elapsed();
    println!("open: {} ms, {BUILD}", took.as_millis());
    (view, dir, took)
}

/// Dispatches `method` and checks that its turn stayed within the
/// budget; its result.
fn within(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let what = format!("{method} {params}");
    let started = Instant::now();
    let result = ok(view, method, params);
    let took = started.elapsed();
    println!("{what}: {} ms, {BUILD}", took.as_millis());
    assert!(took < BUDGET, "{took:?} for {what}, {BUILD}");
    result
}

/// The wrap turns and a page scroll, each within the budget.
fn wrap_off_on_and_scroll(view: &mut EventLoop) {
    let off = within(view, "view.wrap", json!({"enabled": false}));
    assert_eq!(off["enabled"], json!(false), "{off}");
    let on = within(view, "view.wrap", json!({"enabled": true}));
    assert_eq!(on["enabled"], json!(true), "{on}");
    within(view, "view.scroll", json!({"unit": "page", "count": 1}));
}

#[test]
fn a_line_of_16_mib_of_ascii_opens_wraps_scrolls_and_ends_within_the_budget() {
    let text = one_line("the quick brown fox jumps over the lazy dog, 0123456789; ");
    let (mut view, _dir, took) = opened("long.txt", &text);
    assert!(took < BUDGET, "{took:?} to open the line, {BUILD}");
    wrap_off_on_and_scroll(&mut view);
    within(&mut view, "view.goto", json!({"target": "line"}));
    let shown = screen(&mut view);
    assert!(top(&mut view) > 0, "at the end: {shown:?}");
    within(&mut view, "view.goto", json!({"target": "top"}));
    assert_eq!(top(&mut view), 0);
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_opens_wraps_and_scrolls_within_the_budget() {
    // A wide character and a combining mark in every 64 bytes, so in
    // every piece.
    let text =
        one_line("na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57} e\u{301} the lazy dog jumps 0123456789 ");
    let (mut view, _dir, took) = opened("long.txt", &text);
    assert!(took < BUDGET, "{took:?} to open the line, {BUILD}");
    wrap_off_on_and_scroll(&mut view);
}
