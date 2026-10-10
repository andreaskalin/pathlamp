//! `view.cursor` and `view.goto target=line` on the rows of a table.
//!
//! A table's divider is a layout line that shows nothing of the source,
//! and its source range reaches from the header's cells to the first
//! row's. The first row's own layout line starts after the row's
//! leading `|`. A source line is shown by the first layout line that
//! shows text of it, so the first row of a table is its row, never the
//! divider above it.

mod mouse_common;

use mouse_common::*;
use serde_json::json;

const DOC: &str = "\
intro

| a | b |
|---|---|
| one | x |
| two | y |
| three | z |
";

const HEADER: u64 = 3;
const DELIMITER: u64 = 4;
const ROWS: [u64; 3] = [5, 6, 7];

#[test]
fn view_cursor_on_a_table_row_s_source_line_puts_the_cursor_on_that_row() {
    for line in [HEADER].into_iter().chain(ROWS) {
        let mut view = viewing(DOC, 40, 20);
        let result = ok(&mut view, "view.cursor", json!({"line": line}));
        assert_eq!(result["line"], line, "view.cursor line={line}");
        assert_eq!(cursor(&mut view), line);
    }
}

#[test]
fn view_goto_line_on_a_table_row_s_source_line_puts_the_cursor_on_that_row() {
    for line in ROWS {
        let mut view = viewing(DOC, 40, 20);
        ok(
            &mut view,
            "view.goto",
            json!({"target": "line", "value": line}),
        );
        assert_eq!(
            cursor(&mut view),
            line,
            "view.goto target=line value={line}"
        );
    }
}

#[test]
fn the_last_line_of_a_document_that_ends_in_a_table_is_its_last_row() {
    let mut view = viewing(DOC, 40, 20);
    key(&mut view, "G");
    assert_eq!(cursor(&mut view), ROWS[2]);
}

#[test]
fn the_delimiter_s_source_line_is_the_divider() {
    // The line `|---|---|` is drawn as the divider, which shows none of
    // its text: the cursor goes to the divider, whose source starts on
    // the header's line.
    let mut view = viewing(DOC, 40, 20);
    let result = ok(&mut view, "view.cursor", json!({"line": DELIMITER}));
    let (_, divider) = cell_of(&mut view, "┼", 0);
    assert_eq!(result["index"], u64::from(divider) - 2);
    assert_eq!(result["line"], HEADER);
}

#[test]
fn a_one_row_table_s_row_is_reached_too() {
    let mut view = viewing("| a | b |\n|---|---|\n| only | x |\n\nafter\n", 40, 20);
    assert_eq!(ok(&mut view, "view.cursor", json!({"line": 3}))["line"], 3);
    assert_eq!(ok(&mut view, "view.cursor", json!({"line": 5}))["line"], 5);
    assert_eq!(ok(&mut view, "view.cursor", json!({"line": 1}))["line"], 1);
}

#[test]
fn a_source_line_that_no_text_shows_is_the_frame_divider_or_blank_line_drawn_for_it() {
    // A fence is drawn as a frame and a blank line as a blank row: no
    // layout line shows text of them, and each is the last layout line
    // that starts at or before it.
    let text = "para\n\n```\ncode one\ncode two\n```\n\nend\n";
    let mut view = viewing(text, 40, 20);
    let row_of = |view: &mut codeless_tui::EventLoop, needle: &str| {
        u64::from(cell_of(view, needle, 0).1) - 2
    };
    let (top, bottom) = (row_of(&mut view, "┌"), row_of(&mut view, "└"));
    let (one, two) = (row_of(&mut view, "code one"), row_of(&mut view, "code two"));
    for (line, index) in [
        (3, top),
        (4, one),
        (5, two),
        (6, bottom),
        (2, 1),
        (7, bottom + 1),
    ] {
        let result = ok(&mut view, "view.cursor", json!({"line": line}));
        assert_eq!(result["index"], index, "view.cursor line={line}");
        assert_eq!(result["line"], line);
    }
}
