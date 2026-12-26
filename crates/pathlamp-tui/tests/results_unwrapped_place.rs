//! Cutting the rows of a results document and wrapping them again keeps
//! the cursor's entry and its row on the screen, as in a text document.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;
mod results_unwrapped_common;

use pathlamp_tui::EventLoop;
use results_unwrapped_common::*;
use serde_json::json;

/// The entry the cursor is put on, a short one.
const ENTRY: usize = 17;

/// The long entry after it, which ends in a word to search for.
const NEEDLE_ENTRY: usize = 18;

/// Forty entries, every third of three rows when wrapped.
fn lines() -> Vec<String> {
    (1..=40)
        .map(|n| {
            if n % 3 == 0 {
                let end = if n == NEEDLE_ENTRY { "needle" } else { "" };
                format!("zz{n:02}{}{end}", "a".repeat(100))
            } else {
                format!("zz{n:02}")
            }
        })
        .collect()
}

fn long_list() -> (EventLoop, tempfile::TempDir) {
    filtered(&(lines().join("\n") + "\n"), "zz", WIDTH, HEIGHT)
}

/// The cursor's entry, its layout row and the top row.
fn place(view: &mut EventLoop) -> (u64, u64, u64) {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    (cursor(view), index, top(view))
}

/// The cursor's row on the screen; the place is in the middle of the
/// list, on entry `entry`.
fn screen_row(view: &mut EventLoop, entry: usize) -> usize {
    let (line, index, top) = place(view);
    assert_eq!(line, u64::try_from(entry).unwrap(), "the cursor's entry");
    assert!(top > 0, "not at the top: {top}");
    usize::try_from(index - top).unwrap()
}

/// The screen of the cut list with entry `entry` on row `row`.
fn cut_screen(entry: usize, row: usize) -> Vec<String> {
    shown(&lines()[entry - 1 - row..][..BODY], 0)
}

#[test]
fn cutting_and_wrapping_keep_the_entry_and_the_screen() {
    // The cursor near the top of the screen, and near the bottom.
    for from in [30, 1] {
        let (mut view, _dir) = long_list();
        go(&mut view, from);
        go(&mut view, ENTRY);
        let row = screen_row(&mut view, ENTRY);
        let wrapped = body(&mut view);

        cut(&mut view);
        assert_eq!(screen_row(&mut view, ENTRY), row, "cut, from {from}");
        assert_eq!(body(&mut view), cut_screen(ENTRY, row), "from {from}");

        ok(&mut view, "view.wrap", json!({}));
        assert_eq!(screen_row(&mut view, ENTRY), row, "wrapped, from {from}");
        assert_eq!(body(&mut view), wrapped, "from {from}");
    }
}

#[test]
fn wrapping_after_moving_in_the_cut_list_keeps_the_entry_and_its_row() {
    for (from, sideways) in [(30, 0), (30, 20), (1, 0), (1, 20)] {
        let (mut view, _dir) = long_list();
        cut(&mut view);
        go(&mut view, from);
        go(&mut view, ENTRY);
        let row = screen_row(&mut view, ENTRY);
        scroll_to(&mut view, sideways);
        assert_eq!(screen_row(&mut view, ENTRY), row, "scrolled sideways");

        let answer = ok(&mut view, "view.wrap", json!({}));
        assert_eq!(answer, document(true));
        assert_eq!(screen_row(&mut view, ENTRY), row, "{from}, {sideways}");
        let first = body(&mut view)[row].clone();
        assert_eq!(first, format!("zz{ENTRY:02}"), "{from}, {sideways}");
    }
}

/// The cursor on the third row of a long entry, where a search put it.
#[test]
fn a_cursor_on_a_later_row_of_an_entry_returns_to_it() {
    let (mut view, _dir) = long_list();
    go(&mut view, NEEDLE_ENTRY);
    let first_row = place(&mut view).1;
    go(&mut view, 1);
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({ "action": "insert", "text": "needle" }),
    );
    key(&mut view, "enter");
    let row = screen_row(&mut view, NEEDLE_ENTRY);
    let before = place(&mut view);
    assert_eq!(before.1, first_row + 2, "the premise: the third row");
    let wrapped = body(&mut view);

    cut(&mut view);
    assert_eq!(screen_row(&mut view, NEEDLE_ENTRY), row, "cut");
    assert_eq!(body(&mut view), cut_screen(NEEDLE_ENTRY, row));

    ok(&mut view, "view.wrap", json!({}));
    assert_eq!(place(&mut view), before);
    assert_eq!(body(&mut view), wrapped);
}
