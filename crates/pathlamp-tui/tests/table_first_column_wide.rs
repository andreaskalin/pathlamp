//! The first column of a table that scrolls sideways stays in place while it
//! leaves 9 columns or more for the others; a wider one moves with them, for
//! the drawing, the search marks, the mouse and the farthest offset alike.
//!
//! The viewer is 40 columns wide.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;

const WIDTH: usize = 40;

/// The first column's cell, `text` columns wide, and another of 60.
fn table(text: usize, indent: &str) -> String {
    let other = "0123456789".repeat(6);
    format!(
        "{indent}| {}Z | {other} |\n{indent}|---|---|\n{indent}| b | {other} |\n",
        "a".repeat(text - 1)
    )
}

fn scroll(view: &mut EventLoop, offset: usize) -> usize {
    let moved = ok(view, "view.hscroll", json!({ "offset": offset }));
    usize::try_from(moved["offset"].as_u64().unwrap()).unwrap()
}

/// The first columns of `row` in place and the others from `offset` on.
fn beside(row: &str, frozen: usize, offset: usize) -> String {
    let chars: Vec<char> = row.chars().collect();
    let (first, rest) = chars.split_at(frozen);
    let rest = rest.iter().skip(offset).take(WIDTH - frozen);
    let shown: String = first.iter().chain(rest).collect();
    shown.trim_end().to_string()
}

/// Asserts that the table of a first cell of `text` columns behind `prefix`
/// keeps its first `frozen` columns in place, at every offset to the end of
/// its rows.
#[track_caller]
fn assert_kept(text: usize, indent: &str, prefix: &str, frozen: usize) {
    let (mut view, _tmp) = viewing(&table(text, indent), 40, 12);
    let other = "0123456789".repeat(6);
    let row = format!("{prefix} {}Z │ {other} ", "a".repeat(text - 1));
    let end = row.chars().count() - WIDTH;
    assert_eq!(scroll(&mut view, 100_000), end);
    for offset in [0, 1, 20, end] {
        scroll(&mut view, offset);
        assert_eq!(
            screen(&mut view)[1],
            beside(&row, frozen, offset),
            "offset {offset}"
        );
    }
}

#[test]
fn a_first_column_that_leaves_nine_columns_stays() {
    // With its padding and its bar it is 31 columns.
    assert_kept(28, "", "", 31);
}

#[test]
fn a_first_column_that_leaves_eight_columns_moves() {
    assert_kept(29, "", "", 0);
}

#[test]
fn what_a_container_puts_before_the_table_counts() {
    assert_kept(26, "> ", "│ ", 31);
    assert_kept(27, "> ", "│ ", 0);
}

#[test]
fn a_table_of_one_column_wider_than_the_screen_moves() {
    let md = format!("| {}Z |\n|---|\n| b |\n", "a".repeat(60));
    let (mut view, _tmp) = viewing(&md, 40, 12);
    // It would be wrapped otherwise.
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(scroll(&mut view, 100_000), 63 - WIDTH);
    assert_eq!(screen(&mut view)[1], format!("{}Z", "a".repeat(38)));
}

#[test]
fn the_mouse_and_the_search_marks_find_what_a_moved_first_column_shows() {
    let md = table(50, "");
    let (mut view, _tmp) = viewing(&md, 40, 12);
    key(&mut view, "/");
    let typed = json!({"action": "insert", "text": "aaZ"});
    ok(&mut view, "prompt.edit", typed);
    key(&mut view, "enter");
    scroll(&mut view, 20);
    let (x, y) = cell_of(&mut view, "aaZ", 0);
    // Counted from 1: a blank and 47 columns of the cell are before it.
    assert_eq!(x, 1 + 47 - 20 + 1);
    let at = md.find("aaZ").unwrap();
    assert_eq!(source_offset(view.view_mut(), x, y), Some(at));
    assert_eq!(source_offset(view.view_mut(), x + 2, y), Some(at + 2));
    view.draw().unwrap();
    let marked: Vec<u16> = (0..40)
        .filter(|&x| view.front_end().style_at(x, y - 1).unwrap().reverse)
        .collect();
    assert_eq!(marked, [x - 1, x, x + 1]);
}

/// The keys scroll by 8 columns: a character of two columns that one screen
/// cuts is whole on the next.
#[test]
fn the_keys_leave_out_no_wide_character_beside_the_first_column() {
    // The first column is 10 columns with its bar, or 9.
    for (first, columns) in [("abcdefg", 18), ("abcdefg", 19), ("abcdef", 18)] {
        let wide: String = ('一'..).take(48).collect();
        let md = format!("| {first} | {wide} | n |\n|--|--|--|\n| a | b | c |\n");
        let (mut view, _tmp) = viewing(&md, columns, 12);
        ok(&mut view, "view.wrap", json!({"enabled": false}));
        let mut shown = String::new();
        for _ in 0..16 {
            shown += &screen(&mut view)[1];
            key(&mut view, ".");
        }
        for character in wide.chars() {
            let what = format!("{character} at {first}, {columns}");
            assert!(shown.contains(character), "{what}: {shown}");
        }
    }
}
