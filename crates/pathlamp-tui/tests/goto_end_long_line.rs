//! `G` (`view.goto target=line` with no value) goes to the last row of
//! the last source line, not to its first: in a document of one source
//! line wrapped to many rows, or formatted to many, that is the end of
//! the file. Going to a line number keeps the first row of the line.
//!
//! The viewer is 30 columns by 10 rows: the breadcrumbs bar, 8 rows of
//! document and the status line.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 30,
    height: 10,
};

/// The layout line the cursor is on (`view.cursor`'s `index`).
fn cursor_row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

fn document_rows(view: &mut EventLoop) -> u64 {
    info(view)["document"]["rows"].as_u64().unwrap()
}

/// The last row of the document is on screen, holds `end`, and the
/// cursor is on it.
fn assert_at_the_end(view: &mut EventLoop, end: &str) {
    let shown = screen(view);
    let last_row = &shown[shown.len() - 2];
    assert!(last_row.contains(end), "{shown:?}");
    let rows = document_rows(view);
    assert_eq!(
        cursor_row(view),
        top(view) + rows - 1,
        "cursor on the last row: {shown:?}"
    );
    assert!(top(view) > 0, "{shown:?}");
    assert_eq!(cursor(view), 1);
}

#[test]
fn g_in_one_wrapped_line_goes_to_its_last_row() {
    let text = format!("{}END\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    assert_eq!(cursor_row(&mut view), 0);
    ok(&mut view, "view.goto", json!({"target": "line"}));
    assert_at_the_end(&mut view, "END");
}

#[test]
fn the_g_key_goes_to_the_last_row_of_one_wrapped_line() {
    let text = format!("{}END\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    key(&mut view, "G");
    assert_at_the_end(&mut view, "END");
}

#[test]
fn g_in_formatted_one_line_json_goes_to_the_last_row() {
    let items: Vec<String> = (0..40).map(|n| format!("\"k{n}\":{n}")).collect();
    let text = format!("{{{},\"zlast\":true}}\n", items.join(","));
    let (mut view, _tmp) = viewing_file("data.json", &text, SIZE, false);
    ok(&mut view, "view.format", json!({"enabled": true}));
    ok(&mut view, "view.goto", json!({"target": "line"}));
    let shown = screen(&mut view);
    assert!(shown[shown.len() - 3].contains("zlast"), "{shown:?}");
    assert!(shown[shown.len() - 2].starts_with('}'), "{shown:?}");
    let rows = document_rows(&mut view);
    assert_eq!(
        cursor_row(&mut view),
        top(&mut view) + rows - 1,
        "{shown:?}"
    );
}

#[test]
fn g_in_a_document_of_short_lines_still_ends_on_the_last_line() {
    let text = (1..=30).map(|n| format!("line {n}\n")).collect::<String>();
    let (mut view, _tmp) = viewing_file("short.txt", &text, SIZE, false);
    ok(&mut view, "view.goto", json!({"target": "line"}));
    assert_eq!(cursor(&mut view), 30);
    assert_eq!(cursor_row(&mut view), 29);
}

#[test]
fn going_to_a_line_number_lands_on_the_first_row_of_the_line() {
    let text = format!("first\n{}END\nlast\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 2}),
    );
    assert_eq!(cursor(&mut view), 2);
    assert_eq!(cursor_row(&mut view), 1);
    assert_eq!(top(&mut view), 1);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    assert_eq!(cursor_row(&mut view), 0);
}

#[test]
fn going_to_the_only_line_by_number_stays_on_its_first_row() {
    let text = format!("{}END\n", "word ".repeat(200));
    let (mut view, _tmp) = viewing_file("long.txt", &text, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    assert_eq!(cursor_row(&mut view), 0);
    assert_eq!(top(&mut view), 0);
}
