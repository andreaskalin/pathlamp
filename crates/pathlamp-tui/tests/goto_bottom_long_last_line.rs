//! `view.goto target=bottom` (the `end` key) puts the cursor where the
//! reader looks (release 2, goto-bottom-long-last-line): when the last
//! source line wraps to more rows than the screen holds, as plain text,
//! as a markdown paragraph, or as one line of JSON shown formatted, the
//! cursor is on a row of the screen, the last row of the document is on
//! the screen, and `view.cursor` and `view.info` agree with the screen.
//! A motion of one row up and down, and a reload of the unchanged file,
//! then leave the screen where it is. Documents whose last line has one
//! row, that are empty, or that are shorter than the screen behave as
//! before.
//!
//! The docs and the existing tests do not say which row of the last line
//! the cursor is on after `target=bottom` (its last row, or the first
//! row of it that is visible), so these tests demand only that it is on
//! the screen and on the last source line.
//!
//! The viewer is 30 columns by 10 rows: the breadcrumbs bar, 8 rows of
//! document and the status line. The status line and the breadcrumbs
//! are left out of every comparison.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 30,
    height: 10,
};

/// The rows of document the screen holds.
const DOCUMENT: u64 = 8;

/// The layout line the cursor is on (`view.cursor`'s `index`).
fn cursor_row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

/// The document rows of the screen: between the breadcrumbs bar and the
/// status line.
fn document_lines(view: &mut EventLoop) -> Vec<String> {
    let shown = screen(view);
    shown[1..shown.len() - 1].to_vec()
}

/// What the screen shows of the document: where it starts, and its rows.
fn place(view: &mut EventLoop) -> (u64, Vec<String>) {
    (top(view), document_lines(view))
}

/// The cursor is on a row of the screen, on a source line from `first`
/// to `last`, `view.cursor` and `view.info` agree, and the last row of
/// the screen holds `end`, the end of the document.
fn assert_cursor_where_the_reader_looks(view: &mut EventLoop, first: u64, last: u64, end: &str) {
    let from = top(view);
    let lines = document_lines(view);
    let at = ok(view, "view.cursor", json!({}));
    let row = at["index"].as_u64().unwrap();
    let line = at["line"].as_u64().unwrap();
    assert!(
        from <= row && row < from + DOCUMENT,
        "the cursor row {row} is on the screen from {from}: {at}, {lines:?}"
    );
    assert!(
        first <= line && line <= last,
        "the cursor line is in {first}..={last}: {at}, {lines:?}"
    );
    assert_eq!(cursor(view), line, "view.info agrees: {lines:?}");
    assert!(
        lines.last().unwrap().contains(end),
        "the last row of the screen holds {end:?}: {lines:?}"
    );
}

/// The premise of the story: the last block, from source line `start`,
/// has more rows than the screen holds. Going to its first row puts
/// the top there; the bottom is a screen above the end. Leaves the view
/// at the top.
fn assert_long(view: &mut EventLoop, start: u64) {
    ok(view, "view.goto", json!({"target": "line", "value": start}));
    let first_row = top(view);
    ok(view, "view.goto", json!({"target": "bottom"}));
    let bottom = top(view);
    assert!(
        bottom > first_row,
        "the last block starts at row {first_row}, the bottom at {bottom}"
    );
    ok(view, "view.goto", json!({"target": "top"}));
    assert_eq!(top(view), 0);
}

/// One row up and down, and a reload of the file, leave the screen as
/// it is.
fn assert_stable(view: &mut EventLoop, path: &str, first: u64, last: u64, end: &str) {
    let before = place(view);
    ok(view, "view.scroll", json!({"unit": "line", "count": -1}));
    ok(view, "view.scroll", json!({"unit": "line", "count": 1}));
    assert_eq!(place(view), before, "one row up and down");
    assert_cursor_where_the_reader_looks(view, first, last, end);
    ok(view, "doc.reload", json!({"path": path}));
    assert_eq!(place(view), before, "a reload of the unchanged file");
    assert_cursor_where_the_reader_looks(view, first, last, end);
}

fn plain() -> String {
    format!("first\n{}END\n", "word ".repeat(200))
}

/// A paragraph of many short source lines, joined into one wrapped
/// block, after a heading.
fn joined_paragraph() -> String {
    let lines: Vec<String> = (0..80).map(|n| format!("item{n}")).collect();
    format!("# Title\n\n{}\nEND\n", lines.join("\n"))
}

/// A markdown paragraph of one long source line, last in the file.
fn long_markdown() -> String {
    format!("# Title\n\n{}END\n", "word ".repeat(200))
}

fn one_line_json() -> String {
    let items: Vec<String> = (0..40).map(|n| format!("\"k{n}\":{n}")).collect();
    format!("{{{},\"zlast\":true}}\n", items.join(","))
}

fn source_lines(text: &str) -> u64 {
    u64::try_from(text.lines().count()).unwrap()
}

/// Opens `text` as `name` (formatted, for a JSON file), checks the
/// premise for a last block from source line `start`, goes to the
/// bottom by `reach`, checks the screen, and that it is stable.
fn goes_to_the_bottom(
    name: &str,
    text: &str,
    start: u64,
    end: &str,
    format: bool,
    reach: &dyn Fn(&mut EventLoop),
) {
    let (mut view, tmp) = viewing_file(name, text, SIZE, false);
    if format {
        ok(&mut view, "view.format", json!({"enabled": true}));
    }
    assert_long(&mut view, start);
    reach(&mut view);
    let path = tmp.path().join(name);
    let last = if format { 1 } else { source_lines(text) };
    assert_cursor_where_the_reader_looks(&mut view, start, last, end);
    assert_stable(&mut view, path.to_str().unwrap(), start, last, end);
}

fn by_command(view: &mut EventLoop) {
    ok(view, "view.goto", json!({"target": "bottom"}));
}

fn by_key(view: &mut EventLoop) {
    key(view, "end");
}

fn by_key_with_the_column_cursor(view: &mut EventLoop) {
    ok(view, "view.column", json!({"enabled": true}));
    key(view, "end");
}

#[test]
fn bottom_of_a_wrapped_plain_last_line_puts_the_cursor_on_the_screen() {
    goes_to_the_bottom("long.txt", &plain(), 2, "END", false, &by_command);
}

#[test]
fn the_end_key_does_the_same_for_a_wrapped_plain_last_line() {
    goes_to_the_bottom("long.txt", &plain(), 2, "END", false, &by_key);
}

#[test]
fn the_end_key_with_the_column_cursor_does_the_same_for_a_wrapped_plain_last_line() {
    goes_to_the_bottom(
        "long.txt",
        &plain(),
        2,
        "END",
        false,
        &by_key_with_the_column_cursor,
    );
}

#[test]
fn bottom_of_a_long_markdown_last_paragraph_puts_the_cursor_on_the_screen() {
    goes_to_the_bottom("long.md", &long_markdown(), 3, "END", false, &by_command);
}

#[test]
fn the_end_key_does_the_same_for_a_long_markdown_last_paragraph() {
    goes_to_the_bottom("long.md", &long_markdown(), 3, "END", false, &by_key);
}

#[test]
fn the_end_key_with_the_column_cursor_does_the_same_for_a_long_markdown_paragraph() {
    goes_to_the_bottom(
        "long.md",
        &long_markdown(),
        3,
        "END",
        false,
        &by_key_with_the_column_cursor,
    );
}

#[test]
fn bottom_of_a_joined_markdown_paragraph_puts_the_cursor_on_the_screen() {
    goes_to_the_bottom(
        "joined.md",
        &joined_paragraph(),
        3,
        "END",
        false,
        &by_command,
    );
}

#[test]
fn the_end_key_does_the_same_for_a_joined_markdown_paragraph() {
    goes_to_the_bottom("joined.md", &joined_paragraph(), 3, "END", false, &by_key);
}

#[test]
fn the_end_key_with_the_column_cursor_does_the_same_for_a_joined_markdown_paragraph() {
    goes_to_the_bottom(
        "joined.md",
        &joined_paragraph(),
        3,
        "END",
        false,
        &by_key_with_the_column_cursor,
    );
}

#[test]
fn bottom_of_formatted_one_line_json_puts_the_cursor_on_the_screen() {
    goes_to_the_bottom("data.json", &one_line_json(), 1, "}", true, &by_command);
}

#[test]
fn the_end_key_does_the_same_for_formatted_one_line_json() {
    goes_to_the_bottom("data.json", &one_line_json(), 1, "}", true, &by_key);
}

#[test]
fn the_end_key_with_the_column_cursor_does_the_same_for_formatted_one_line_json() {
    goes_to_the_bottom(
        "data.json",
        &one_line_json(),
        1,
        "}",
        true,
        &by_key_with_the_column_cursor,
    );
}

/// Guards: what `target=bottom` did before holds. A last line of one
/// row ends the document on the screen, with the cursor on its row.
fn assert_one_row_end(name: &str, text: &str) {
    let (mut view, tmp) = viewing_file(name, text, SIZE, false);
    by_command(&mut view);
    assert_eq!(top(&mut view), 30 - DOCUMENT);
    assert_eq!(cursor_row(&mut view), 29);
    assert_cursor_where_the_reader_looks(&mut view, 30, 30, "line 30");
    let path = tmp.path().join(name);
    assert_stable(&mut view, path.to_str().unwrap(), 30, 30, "line 30");
}

fn thirty_lines() -> String {
    (1..=30).map(|n| format!("line {n}\n")).collect()
}

#[test]
fn a_last_line_of_one_row_ends_the_document_on_the_screen() {
    assert_one_row_end("short.txt", &thirty_lines());
}

#[test]
fn a_last_line_of_one_row_without_a_final_line_break_does_the_same() {
    let text = thirty_lines();
    assert_one_row_end("short.txt", text.trim_end());
}

#[test]
fn bottom_of_an_empty_file_stays_at_the_top() {
    let (mut view, _tmp) = viewing_file("empty.txt", "", SIZE, false);
    by_command(&mut view);
    assert_eq!(top(&mut view), 0);
    assert_eq!(cursor_row(&mut view), 0);
    by_key(&mut view);
    assert_eq!(top(&mut view), 0);
}

#[test]
fn bottom_of_a_file_shorter_than_the_screen_stays_at_the_top() {
    let text = "one\ntwo\nthree\n";
    let (mut view, _tmp) = viewing_file("three.txt", text, SIZE, false);
    by_command(&mut view);
    assert_eq!(top(&mut view), 0);
    assert_eq!(cursor(&mut view), 3);
    assert_eq!(cursor_row(&mut view), 2);
    assert!(document_lines(&mut view)[2].contains("three"));
}
