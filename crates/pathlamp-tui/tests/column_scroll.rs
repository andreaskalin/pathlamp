//! In the cursor mode the cursor moves and the text stays (P48): a
//! motion of the column cursor scrolls the view only when the cursor's
//! row would be outside it, and then by what brings that row to the
//! nearest edge. The scroll margin of the pager's cursor line does not
//! apply; the pager's own motions keep it, with the column on too.
//!
//! The viewer is 30 by 12: ten document rows, a margin of 2.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const W: u16 = 30;
const H: u16 = 12;
const ROWS: u64 = 10;

/// Sixty lines `line N word`, one row each.
fn text() -> String {
    (1..=60).map(|n| format!("line {n} word\n")).collect()
}

/// The view scrolled so that line `first` is its top row, the cursor
/// line on it and the column off.
fn from_line(first: usize) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(&text(), "long.txt", W, H);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": first}),
    );
    assert_eq!(top(&mut view), first as u64 - 1);
    (view, tmp)
}

fn index(view: &mut EventLoop) -> u64 {
    num(&report(view), "index") as u64
}

fn row(view: &mut EventLoop, dir: &str, count: i64) {
    go(view, "row", dir, count);
}

#[test]
fn turning_the_column_on_scrolls_nothing_wherever_the_cursor_line_is() {
    let (mut view, _tmp) = from_line(21);
    column_on(&mut view);
    assert_eq!((top(&mut view), index(&mut view)), (20, 20));
    column_off(&mut view);
    let (mut view, _tmp) = selecting(&text(), "long.txt", W, H);
    ok(&mut view, "view.goto", json!({"target": "bottom"}));
    let was = top(&mut view);
    column_on(&mut view);
    assert_eq!(top(&mut view), was);
}

#[test]
fn row_moves_the_cursor_and_not_the_text_until_it_would_pass_the_last_row() {
    let (mut view, _tmp) = from_line(21);
    column_on(&mut view);
    row(&mut view, "next", 4);
    // Rows 4 to 9 of the view: the top stays, the cursor goes down.
    for at in 25..=29 {
        row(&mut view, "next", 1);
        assert_eq!((top(&mut view), index(&mut view)), (20, at));
    }
    assert_eq!(index(&mut view), 20 + ROWS - 1, "on the last row");
    // From the last row on, a row a step.
    for step in 1..=5 {
        row(&mut view, "next", 1);
        assert_eq!(
            (top(&mut view), index(&mut view)),
            (20 + step, 29 + step),
            "step {step}"
        );
    }
}

#[test]
fn row_up_moves_the_cursor_until_the_first_row_and_then_the_view_a_row_a_step() {
    let (mut view, _tmp) = from_line(21);
    column_on(&mut view);
    row(&mut view, "next", 3);
    for at in (20..=22).rev() {
        row(&mut view, "prev", 1);
        assert_eq!((top(&mut view), index(&mut view)), (20, at));
    }
    for step in 1..=5 {
        row(&mut view, "prev", 1);
        assert_eq!(
            (top(&mut view), index(&mut view)),
            (20 - step, 20 - step),
            "step {step}"
        );
    }
}

#[test]
fn a_count_of_rows_beyond_the_view_brings_the_cursor_s_row_to_the_nearest_edge() {
    let (mut view, _tmp) = from_line(21);
    column_on(&mut view);
    row(&mut view, "next", 15);
    assert_eq!((top(&mut view), index(&mut view)), (26, 35));
    row(&mut view, "prev", 12);
    assert_eq!((top(&mut view), index(&mut view)), (23, 23));
    row(&mut view, "next", 500);
    assert_eq!((top(&mut view), index(&mut view)), (50, 59));
    row(&mut view, "prev", 500);
    assert_eq!((top(&mut view), index(&mut view)), (0, 0));
}

#[test]
fn char_and_the_words_at_the_last_row_scroll_one_row_and_no_more() {
    for target in ["char", "word", "word_end"] {
        let (mut view, _tmp) = from_line(21);
        // The last character of the view's last row.
        place(&mut view, 30, 12);
        assert_eq!((top(&mut view), index(&mut view)), (20, 29), "{target}");
        next(&mut view, target);
        assert_eq!(
            (top(&mut view), index(&mut view)),
            (21, 30),
            "{target}: onto the row below"
        );
        // Inside the view again nothing scrolls.
        prev(&mut view, target);
        prev(&mut view, target);
        assert_eq!(top(&mut view), 21, "{target}");
    }
}

#[test]
fn char_and_the_words_at_the_first_row_scroll_one_row_and_no_more() {
    for target in ["char", "word", "word_end"] {
        let (mut view, _tmp) = from_line(21);
        place(&mut view, 21, 1);
        assert_eq!((top(&mut view), index(&mut view)), (20, 20), "{target}");
        prev(&mut view, target);
        assert_eq!(
            (top(&mut view), index(&mut view)),
            (19, 19),
            "{target}: onto the row above"
        );
        next(&mut view, target);
        next(&mut view, target);
        assert_eq!(top(&mut view), 19, "{target}");
    }
}

#[test]
fn the_ends_of_the_row_and_find_scroll_nothing_on_the_first_and_the_last_row() {
    for line in [21, 30] {
        let (mut view, _tmp) = from_line(21);
        place(&mut view, line, 3);
        edge(&mut view, "line_end");
        edge(&mut view, "line_start");
        seek(&mut view, "find", "w", "next", 1);
        seek(&mut view, "till", "l", "prev", 1);
        assert_eq!(top(&mut view), 20, "line {line}");
    }
}

#[test]
fn placing_the_cursor_on_a_character_in_the_view_scrolls_nothing() {
    let (mut view, _tmp) = from_line(21);
    for line in [21, 22, 25, 29, 30] {
        place(&mut view, line, 4);
        assert_eq!(top(&mut view), 20, "line {line}");
    }
    // Outside it, the row comes to the nearest edge.
    place(&mut view, 33, 1);
    assert_eq!((top(&mut view), index(&mut view)), (23, 32));
    place(&mut view, 20, 1);
    assert_eq!((top(&mut view), index(&mut view)), (19, 19));
}

#[test]
fn a_click_in_the_mode_on_the_first_or_the_last_row_scrolls_nothing() {
    let (mut view, _tmp) = from_line(21);
    column_on(&mut view);
    click(&mut view, 6, 2);
    assert_eq!(here(&mut view), (21, 6));
    assert_eq!(top(&mut view), 20);
    click(&mut view, 3, H - 1);
    assert_eq!(here(&mut view), (30, 3));
    assert_eq!(top(&mut view), 20);
    click(&mut view, 3, 3);
    assert_eq!(top(&mut view), 20);
}

#[test]
fn the_pager_s_cursor_line_keeps_its_margin_with_the_column_off() {
    let (mut view, _tmp) = from_line(21);
    ok(&mut view, "view.cursor", json!({"line": 30}));
    assert_eq!(top(&mut view), 22, "two rows below the cursor line");
    ok(&mut view, "view.cursor", json!({"line": 23}));
    assert_eq!(top(&mut view), 20);
}

#[test]
fn the_pager_s_scroll_is_what_it_was_with_the_column_on_and_the_cursor_follows() {
    let steps = [
        json!({"unit": "line", "count": 1}),
        json!({"unit": "line", "count": 3}),
        json!({"unit": "half_page"}),
        json!({"unit": "page"}),
        json!({"unit": "line", "count": -2}),
        json!({"unit": "page", "count": -1}),
        json!({"unit": "half_page", "count": -1}),
    ];
    let (mut off, _tmp) = from_line(21);
    let (mut on, _tmp) = from_line(21);
    place(&mut on, 21, 6);
    for step in steps {
        let without = ok(&mut off, "view.scroll", step.clone());
        let with = ok(&mut on, "view.scroll", step.clone());
        assert_eq!(with, without, "{step}");
        assert_eq!(cursor(&mut on), cursor(&mut off), "{step}");
        assert_eq!(here(&mut on).1, 6, "{step}: the column is kept");
    }
    // A line asked for without a column is the pager's cursor line too.
    ok(&mut on, "view.cursor", json!({"line": 5}));
    ok(&mut off, "view.cursor", json!({"line": 5}));
    assert_eq!(top(&mut on), top(&mut off));
}
