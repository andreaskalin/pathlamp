//! A reload that loses the place does not scroll when the new place is on
//! the screen already (typed-place-after-resize, release 2).
//!
//! The fixture is a line of ten rows between short ones, its start on the
//! screen and the cursor on its seventh row.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use column_motions_common::*;
use mouse_common::key;
use mouse_select_common::selecting;
use pathlamp_tui::EventLoop;
use reload_while_typing_common::{reload, type_keys};
use serde_json::json;
use tempfile::TempDir;
use typed_place_common::{Screen, screen};

/// Thirty short lines, `line`, and thirty more.
fn text(line: &str) -> String {
    let short = |from: usize| (from..from + 30).map(|n| format!("short {n}\n"));
    let before: String = short(1).collect();
    let after: String = short(32).collect();
    format!("{before}{line}\n{after}")
}

/// Rows of 40 columns, row `n` made of `word(n)`.
fn rows(word: impl Fn(usize) -> &'static str) -> String {
    (0..10).map(|n| word(n).repeat(10)).collect()
}

fn long() -> String {
    rows(|_| "abc ")
}

/// A viewer of 40 by 16 with the long line starting on the sixth row of
/// the document and the cursor on the line's seventh row.
fn viewer() -> (EventLoop, TempDir) {
    let (mut view, tmp) = selecting(&text(&long()), "a.txt", 40, 16);
    column_on(&mut view);
    place(&mut view, 31, 6 * 40 + 3);
    assert_eq!(screen(&mut view).top, 23, "the fixture: the top row");
    (view, tmp)
}

fn assert_not_scrolled(before: &Screen, after: &Screen) {
    assert_eq!(after.top, before.top, "the top row: {after:?}");
    let index = num(&after.at, "index") as u64;
    assert!(
        (after.top..after.top + 14).contains(&index),
        "the cursor is on the screen: {after:?}"
    );
}

/// Another line in its place: the cursor goes to the start of the line.
#[test]
fn a_line_replaced_does_not_scroll() {
    let (mut view, _tmp) = viewer();
    let before = screen(&mut view);
    reload(&mut view, &text(&rows(|_| "XYZW")));
    let after = screen(&mut view);
    assert_eq!(
        (&after.at["line"], &after.at["col"]),
        (&json!(31), &json!(1))
    );
    assert_not_scrolled(&before, &after);
}

/// Rows five to eight of the line are changed, the cursor's among them.
#[test]
fn a_change_around_the_cursor_does_not_scroll() {
    let (mut view, _tmp) = viewer();
    let before = screen(&mut view);
    let changed = rows(|n| if (4..8).contains(&n) { "XYZW" } else { "abc " });
    reload(&mut view, &text(&changed));
    let after = screen(&mut view);
    assert_not_scrolled(&before, &after);
}

#[test]
fn a_line_replaced_while_a_search_is_typed_does_not_scroll() {
    let (mut view, _tmp) = viewer();
    key(&mut view, "/");
    type_keys(&mut view, "nothere");
    let before = screen(&mut view);
    reload(&mut view, &text(&rows(|_| "XYZW")));
    let after = screen(&mut view);
    assert_not_scrolled(&before, &after);
}
