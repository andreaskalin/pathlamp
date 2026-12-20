//! Cases of pane-close-place beyond its acceptance tests
//! (`pane_close_place.rs`): what becomes of the place left for the
//! directory pane or the help when the document, the layout or the
//! session's location changes meanwhile. A viewer is compared with one
//! that looked at neither, or with the jump alone.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod pane_close_common;

use mouse_select_common::*;
use pane_close_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// The line the session has the cursor on.
fn session_line(view: &mut EventLoop) -> usize {
    let info = ok(view, "session.info", json!({}));
    usize::try_from(info["location"]["pos"]["line"].as_u64().unwrap()).unwrap()
}

/// What the reader sees, the view and the session being on the same line.
fn agreed(view: &mut EventLoop, what: &str) -> Seen {
    let at = seen(view);
    assert_eq!(at.line, session_line(view), "the session's line: {what}");
    at
}

/// Moves the column cursor `count` words on, which places the cursor at
/// no offset, as a goto does.
fn by_words(view: &mut EventLoop, count: usize) {
    let word = json!({ "target": "word", "direction": "next", "count": count });
    ok(view, "view.goto", word);
}

const PANE_AND_HELP: [(&str, Act, Act); 2] = [("pane", dash, dash), ("help", f1, q)];

#[test]
fn the_cursor_mode_ended_by_the_pane_leaves_the_line_its_character_was_on() {
    let text = "first words here\nsecond line words\nthird line words here\n";
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = selecting(text, "doc.md", 60, HEIGHT);
        ok(&mut view, "view.column", json!({ "enabled": true }));
        by_words(&mut view, 8);
        assert_eq!(agreed(&mut view, what).line, 3, "the premise");
        there(&mut view);
        back(&mut view);
        let at = agreed(&mut view, what);
        assert_eq!((at.line, at.col), (3, None), "the mode ended: {what}");
    }
}

#[test]
fn the_text_of_the_cursor_mode_is_on_its_row_after_a_resize_meanwhile() {
    for (what, there, back) in PANE_AND_HELP {
        for width in [22, 44] {
            let place = |view: &mut EventLoop| {
                // The character is the last word of its row, not the first.
                by_words(view, 5);
            };
            let (mut view, _tmp) = prepared(false, Top::Line, true);
            place(&mut view);
            there(&mut view);
            resize(&mut view, width);
            back(&mut view);
            let (mut alone, _tmp) = prepared(false, Top::Line, true);
            place(&mut alone);
            resize(&mut alone, width);
            let (at, wanted) = (agreed(&mut view, what), seen(&mut alone));
            assert_eq!(
                (at.index, at.top, &at.rows),
                (wanted.index, wanted.top, &wanted.rows),
                "{what}, {width} columns"
            );
        }
    }
}

/// Paragraphs, and a table whose second column wraps at 40 columns.
fn table() -> String {
    let words = |n: usize| format!("alpha {n} beta gamma\ndelta epsilon zeta eta theta\n\n");
    let row = "| one | two three four five six seven eight nine |\n\n";
    (1..=12)
        .map(|n| words(n) + "| a | b |\n|---|---|\n" + row)
        .collect()
}

/// A viewer in the cursor mode on the first row of the table row on line
/// `line`, on a word that a narrower table has on a later row.
fn on_a_table(line: usize) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(&table(), "doc.md", 40, HEIGHT);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    let at = json!({ "line": line, "col": 30 });
    ok(&mut view, "view.cursor", at);
    (view, tmp)
}

#[test]
fn the_row_of_a_table_is_given_back_after_the_cursor_mode() {
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = on_a_table(55);
        let before = seen(&mut view);
        assert!(before.cursor_row().contains("three four"), "{before:?}");
        there(&mut view);
        back(&mut view);
        let after = agreed(&mut view, what);
        assert_eq!(after.index, before.index, "the cursor: {what}");
        assert_eq!(after.top, before.top, "the top: {what}");
        assert_eq!(after.rows, before.rows, "the screen: {what}");
    }
}

#[test]
fn the_view_and_the_session_agree_on_a_tables_divider_after_the_cursor_mode() {
    for (what, there, back) in PANE_AND_HELP {
        let (mut view, _tmp) = selecting(&table(), "doc.md", 40, HEIGHT);
        ok(&mut view, "view.column", json!({ "enabled": true }));
        ok(
            &mut view,
            "view.scroll",
            json!({ "unit": "line", "count": 4 }),
        );
        let before = agreed(&mut view, what);
        assert_eq!(before.line, 5, "on the divider: {before:?}");
        there(&mut view);
        back(&mut view);
        let after = agreed(&mut view, what);
        assert_eq!((after.index, after.top), (before.index, before.top));
    }
}
