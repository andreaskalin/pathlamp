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
//! The bound is not a frame: it leaves room for a CI runner, up to 4.6
//! times slower than the development machine in a debug build, and still fails
//! on the cost this story removed, when the open and each wrap turn laid
//! the whole line out, 1.2 to 1.5 s in a release build and 8 to 9.5 s in
//! a debug build (long-line-layout-cost, "As built"; the precedent is
//! search-budget-on-runners).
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

/// The bound on one turn, in a debug build and in a release build. Here
/// the slowest turn takes about 500 ms in debug and 115 ms in release
/// (the first sideways scroll of the line that is not ASCII: 145 ms to
/// measure all 8192 pieces chopped and 240 ms to lay out the 33 pieces,
/// 64 KiB, of its window, in a debug build). On the hosted runners that
/// turn took 1407 to 2295 ms in debug, up to 4.6 times here, so the debug
/// bound is 4000 ms (1.7 times the slowest); the release bound is 400 ms.
/// Before the pieces the open and the wrap turns took 8 to 9.5 s in debug
/// and 1.2 to 1.5 s in release, and before sideways-reach-cost that
/// sideways scroll 5.4 s and 560 ms, so a debug bound of 4000 ms still
/// fails on each of them (on a runner they were slower still).
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(4000)
} else {
    Duration::from_millis(400)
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
    wrap_on_and_scroll(view);
}

/// The turn that turns wrapping on again and a page scroll, each within
/// the budget.
fn wrap_on_and_scroll(view: &mut EventLoop) {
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
    let scrolled = within(&mut view, "view.hscroll", json!({"offset": 10}));
    assert_eq!(scrolled["offset"], json!(10), "{scrolled}");
}

/// A line of 16 MiB with a wide character and a combining mark in every
/// 64 bytes, so in every piece.
fn not_ascii() -> String {
    one_line("na\u{ef}ve caf\u{e9} \u{6f22}\u{5b57} e\u{301} the lazy dog jumps 0123456789 ")
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_wraps_again_and_scrolls_within_the_budget() {
    let (mut view, _dir, _) = opened("long.txt", &not_ascii());
    let started = Instant::now();
    let off = ok(&mut view, "view.wrap", json!({"enabled": false}));
    println!(
        "view.wrap off: {} ms, {BUILD}",
        started.elapsed().as_millis()
    );
    assert_eq!(off["enabled"], json!(false), "{off}");
    wrap_on_and_scroll(&mut view);
}

/// The open of a line that is not ASCII: the piece table finds each
/// cut near its mark, not by walking the graphemes of the whole line
/// (long-line-non-ascii-cost).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_opens_within_the_budget() {
    let (_view, _dir, took) = opened("long.txt", &not_ascii());
    assert!(took < BUDGET, "{took:?} to open the line, {BUILD}");
}

/// The turn that turns wrapping off on a line that is not ASCII. A
/// chopped piece is measured without being laid out, then laid out
/// once (long-line-non-ascii-cost), each piece once in the turn and
/// each grapheme measured once (chopped-turn-cost).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_turns_wrapping_off_within_the_budget() {
    let (mut view, _dir, _) = opened("long.txt", &not_ascii());
    let off = within(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(off["enabled"], json!(false), "{off}");
}

/// The first sideways scroll of a line that is not ASCII, from the
/// wrapped view: it measures every piece chopped to find where the
/// scroll stops, each piece counted from its bytes and its stretches
/// that are not ASCII (sideways-reach-cost).
#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_scrolls_sideways_within_the_budget() {
    let (mut view, _dir, _) = opened("long.txt", &not_ascii());
    let scrolled = within(&mut view, "view.hscroll", json!({"offset": 10}));
    assert_eq!(scrolled["offset"], json!(10), "{scrolled}");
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
    let (mut view, _dir, _) = opened("long.txt", &not_ascii_with_tabs());
    within(&mut view, "view.goto", json!({"target": "line"}));
    assert!(top(&mut view) > 0, "at the end: {:?}", screen(&mut view));
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_goes_to_the_bottom_within_the_budget() {
    let (mut view, _dir, _) = opened("long.txt", &not_ascii_with_tabs());
    within(&mut view, "view.goto", json!({"target": "bottom"}));
    assert!(top(&mut view) > 0, "at the bottom: {:?}", screen(&mut view));
}

#[test]
fn a_line_of_16_mib_with_text_that_is_not_ascii_reloads_at_its_end_within_the_budget() {
    let (mut view, dir, _) = opened("long.txt", &not_ascii_with_tabs());
    let path = dir.path().join("long.txt");
    ok(&mut view, "view.goto", json!({"target": "line"}));
    within(
        &mut view,
        "doc.reload",
        json!({"path": path.to_str().unwrap()}),
    );
    assert!(
        top(&mut view) > 0,
        "after the reload: {:?}",
        screen(&mut view)
    );
}
