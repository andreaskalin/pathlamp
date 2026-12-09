//! A search in the cursor mode in a wrapping document that is scrolled
//! sideways (and so laid out chopped), and `view.wrap` with the column
//! cursor on a wrapped row, keep their place by the source text, not by
//! the row of a layout that was left (release 2, wrap-long-lines).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::json;

const W: u16 = 40;
const H: u16 = 12;

/// 40 lines of 100 columns; lines 5 and 30 have `NEEDLE` at column 20.
fn text() -> String {
    let mut text = String::new();
    for line in 1..=40 {
        let mut row = format!("{line:>3} {}", "ab".repeat(48));
        if line == 5 || line == 30 {
            row.replace_range(19..25, "NEEDLE");
        }
        text.push_str(&row);
        text.push('\n');
    }
    text
}

fn doc() -> (EventLoop, tempfile::TempDir) {
    selecting(&text(), "doc.txt", W, H)
}

fn hscroll(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["hscroll"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_search_in_the_mode_keeps_the_scroll_and_the_place_of_a_chopped_view() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    ok(&mut view, "view.hscroll", json!({"count": 8}));
    assert_eq!(hscroll(&mut view), 8);
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "NEEDLE"}),
    );
    key(&mut view, "enter");
    assert_eq!(here(&mut view), (5, 20));
    assert_eq!(hscroll(&mut view), 8, "the match is on the screen shown");
    let rows = screen(&mut view);
    assert!(
        rows[5].contains("NEEDLE"),
        "line 5 is the fifth row: {rows:#?}"
    );
}

#[test]
fn view_wrap_keeps_the_column_cursor_on_its_row() {
    // Where a row motion leads from the cursor says which row it is on.
    let (mut plain, _tmp) = doc();
    place(&mut plain, 1, 90);
    let expected = go(&mut plain, "row", "next", 1);
    let (mut view, _tmp) = doc();
    assert_eq!(place(&mut view, 1, 90), (1, 90));
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(here(&mut view), (1, 90));
    assert_eq!(go(&mut view, "row", "next", 1), expected);
}

#[test]
fn cancelling_a_search_in_a_chopped_view_puts_the_cursor_and_the_scroll_back() {
    let (mut view, _tmp) = doc();
    place(&mut view, 7, 12);
    ok(&mut view, "view.hscroll", json!({"count": 8}));
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "NEEDLE"}),
    );
    key(&mut view, "esc");
    assert_eq!(here(&mut view), (7, 12));
    assert_eq!(hscroll(&mut view), 8);
}

#[test]
fn a_search_to_a_match_off_the_screen_keeps_the_scroll_and_finds_the_match() {
    let (mut view, _tmp) = doc();
    place(&mut view, 10, 1);
    ok(&mut view, "view.hscroll", json!({"count": 8}));
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "NEEDLE"}),
    );
    key(&mut view, "enter");
    assert_eq!(here(&mut view), (30, 20));
    assert_eq!(hscroll(&mut view), 8);
    assert!(
        screen(&mut view).iter().any(|row| row.contains("NEEDLE")),
        "the match is shown"
    );
}
