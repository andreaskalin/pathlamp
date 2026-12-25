//! A very long line does not stall the viewer (release 2,
//! long-line-layout-cost): on a file of one line of 16 MiB, the turn
//! that opens it wrapped, the turns that turn wrapping off and on
//! again, a page scroll, going to the end (`G`) and back to the top, and
//! the first sideways scroll from the wrapped view (chopped-turn-cost)
//! each stay within the bound. The same
//! for the open, the wrap turns and a page scroll on a line whose every
//! piece has text that is not ASCII, whose cuts are not found from the
//! bytes beside their marks and whose pieces are not measured from their
//! bytes (long-line-non-ascii-cost), and for the first sideways scroll
//! of that line from the wrapped view, which measures every piece chopped
//! to find the widest line (sideways-reach-cost).
//!
//! The bound is not a frame: it is in times a reference measured beside the
//! turns (`turn_budget`), so that a slow machine passes, and a turn that
//! lays out or measures too much of the line still fails.
//!
//! The viewer lays out and measures the pieces of the line near the
//! screen (`pathlamp_layout::Pieces`), not the line. The files are made
//! in a temporary directory, not kept in the repository.

mod mouse_common;
mod turn_budget;

use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use turn_budget::{Turns, within};

/// The bound on one turn, in times the reference. The slowest turns are the
/// first sideways scroll of the line that is not ASCII, which measures all
/// 8192 pieces and lays out 33 (at most 17 in a debug build and 25 in a
/// release build), and the reload at the end of such a line (23 and 25). An
/// open or a wrap turn that lays the whole line out is 98 or more, and a
/// sideways scroll that lays every piece out to find the widest 237 or more;
/// as it was before sideways-reach-cost, 172 and 95 (2026-12-25).
const BOUND: f64 = if cfg!(debug_assertions) { 40.0 } else { 50.0 };

const SIZE: Size = Size {
    width: 100,
    height: 30,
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

/// A viewer on `text` saved as `long.txt`, and how long the open and the
/// first frame took.
fn opened(text: &str) -> (EventLoop, tempfile::TempDir, Duration) {
    let (dir, path) = file("long.txt", text);
    let session = pathlamp_core::Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    let started = Instant::now();
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, dir, started.elapsed())
}

/// Dispatches `method`, one of `turns`; its result.
fn turn(turns: &mut Turns, view: &mut EventLoop, method: &str, params: Value) -> Value {
    let what = format!("{method} {params}");
    let started = Instant::now();
    let result = ok(view, method, params);
    turns.took(&what, started.elapsed());
    result
}

/// The turn that turns wrapping off.
fn wrap_off(turns: &mut Turns, view: &mut EventLoop) {
    let off = turn(turns, view, "view.wrap", json!({"enabled": false}));
    assert_eq!(off["enabled"], json!(false), "{off}");
}

/// The turn that turns wrapping on again, and a page scroll.
fn wrap_on_and_scroll(turns: &mut Turns, view: &mut EventLoop) {
    let on = turn(turns, view, "view.wrap", json!({"enabled": true}));
    assert_eq!(on["enabled"], json!(true), "{on}");
    let page = json!({"unit": "page", "count": 1});
    turn(turns, view, "view.scroll", page);
}

/// The first sideways scroll of a viewer: a later one has the widest line
/// from this one.
fn scroll_sideways(turns: &mut Turns, view: &mut EventLoop) {
    let scrolled = turn(turns, view, "view.hscroll", json!({"offset": 10}));
    assert_eq!(scrolled["offset"], json!(10), "{scrolled}");
}

#[test]
fn a_line_of_16_mib_of_ascii_opens_wraps_scrolls_and_ends_within_the_budget() {
    let text = one_line("the quick brown fox jumps over the lazy dog, 0123456789; ");
    within(BOUND, |turns| {
        let (mut view, _dir, took) = opened(&text);
        turns.took("open", took);
        wrap_off(turns, &mut view);
        wrap_on_and_scroll(turns, &mut view);
        turn(turns, &mut view, "view.goto", json!({"target": "line"}));
        let shown = screen(&mut view);
        assert!(top(&mut view) > 0, "at the end: {shown:?}");
        turn(turns, &mut view, "view.goto", json!({"target": "top"}));
        assert_eq!(top(&mut view), 0);
        scroll_sideways(turns, &mut view);
    });
}

/// A line of 16 MiB with a wide character and a combining mark in every
/// 64 bytes, so in every piece.
fn not_ascii() -> String {
    one_line("na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57} e\u{301} the lazy dog jumps 0123456789 ")
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_wraps_again_and_scrolls_within_the_budget() {
    let text = not_ascii();
    within(BOUND, |turns| {
        let (mut view, _dir, _) = opened(&text);
        let off = ok(&mut view, "view.wrap", json!({"enabled": false}));
        assert_eq!(off["enabled"], json!(false), "{off}");
        wrap_on_and_scroll(turns, &mut view);
    });
}

/// The open of a line that is not ASCII: the piece table finds each
/// cut near its mark, not by walking the graphemes of the whole line
/// (long-line-non-ascii-cost).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_opens_within_the_budget() {
    let text = not_ascii();
    within(BOUND, |turns| {
        let (_view, _dir, took) = opened(&text);
        turns.took("open", took);
    });
}

/// The turn that turns wrapping off on a line that is not ASCII. A
/// chopped piece is measured without being laid out, then laid out
/// once (long-line-non-ascii-cost), each piece once in the turn and
/// each grapheme measured once (chopped-turn-cost).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_turns_wrapping_off_within_the_budget() {
    let text = not_ascii();
    within(BOUND, |turns| {
        let (mut view, _dir, _) = opened(&text);
        wrap_off(turns, &mut view);
    });
}

/// The first sideways scroll of a line that is not ASCII, from the
/// wrapped view: it measures every piece chopped to find where the
/// scroll stops, each piece counted from its bytes and its stretches
/// that are not ASCII (sideways-reach-cost).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_scrolls_sideways_within_the_budget() {
    let text = not_ascii();
    within(BOUND, |turns| {
        let (mut view, _dir, _) = opened(&text);
        scroll_sideways(turns, &mut view);
    });
}

/// A line of 16 MiB with wide characters, combining marks and tabs in
/// every 64 bytes or so, and so in every piece.
fn not_ascii_with_tabs() -> String {
    one_line("na\u{ef}ve\tcaf\u{e9} \u{6f22}\u{5b57}\u{1f600} e\u{301}\tthe lazy dog 0123456789 ")
}

/// The end of a line that is not ASCII (`end`, `G`) and a reload with the
/// cursor there: the heights of the pieces are counted without laying
/// each out (long-line-not-ascii-heights; release before: 2.7 s, 1.5 to
/// 2.9 s and 2.9 s).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_goes_to_its_end_within_the_budget() {
    let text = not_ascii_with_tabs();
    within(BOUND, |turns| {
        let (mut view, _dir, _) = opened(&text);
        turn(turns, &mut view, "view.goto", json!({"target": "line"}));
        assert!(top(&mut view) > 0, "at the end: {:?}", screen(&mut view));
    });
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_goes_to_the_bottom_within_the_budget() {
    let text = not_ascii_with_tabs();
    within(BOUND, |turns| {
        let (mut view, _dir, _) = opened(&text);
        turn(turns, &mut view, "view.goto", json!({"target": "bottom"}));
        assert!(top(&mut view) > 0, "at the bottom: {:?}", screen(&mut view));
    });
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_reloads_at_its_end_within_the_budget() {
    let text = not_ascii_with_tabs();
    within(BOUND, |turns| {
        let (mut view, dir, _) = opened(&text);
        let path = dir.path().join("long.txt");
        ok(&mut view, "view.goto", json!({"target": "line"}));
        let path = json!({"path": path.to_str().unwrap()});
        turn(turns, &mut view, "doc.reload", path);
        assert!(
            top(&mut view) > 0,
            "after the reload: {:?}",
            screen(&mut view)
        );
    });
}
