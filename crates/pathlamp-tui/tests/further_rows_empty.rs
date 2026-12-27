//! The row of a record whose cells are all empty is on the record's source
//! line, whether the column cursor is on or not.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

/// The records with empty cells are on lines 2, 4 and 5 of six.
const TEXT: &str = "k,wide\n,\na,first\n,\n\"\",\"\"\nx,y\n";

/// The layout line of source line `line`: the rule under the header is one
/// too.
fn row_of(line: usize) -> usize {
    line
}

fn offset_of(line: usize) -> usize {
    TEXT.split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum()
}

#[test]
fn the_column_cursor_is_at_the_start_of_the_record() {
    for line in [2, 4, 5] {
        let (mut view, _dir) = wrapped("t.csv", TEXT);
        while index(&mut view) < row_of(line) {
            key(&mut view, "j");
        }
        let on = ok(&mut view, "view.column", json!({"enabled": true}));
        let wanted = json!({"enabled": true, "line": line, "col": 1, "offset": offset_of(line)});
        assert_eq!(on, wanted);
        assert_eq!(status_line(&mut view), line);
    }
}

#[test]
fn the_row_says_the_line_of_the_record() {
    let (mut view, _dir) = wrapped("t.csv", TEXT);
    while index(&mut view) < row_of(6) {
        key(&mut view, "j");
        let row = index(&mut view);
        if row >= 2 {
            assert_eq!(status_line(&mut view), row, "row {row}");
        }
    }
}

#[test]
fn a_click_on_the_empty_row_puts_the_cursor_on_it() {
    for column in [false, true] {
        for line in [2, 4, 5] {
            let (mut view, _dir) = wrapped("t.csv", TEXT);
            ok(&mut view, "view.column", json!({ "enabled": column }));
            // The breadcrumbs are the first row of the screen.
            click(&mut view, 7, u16::try_from(row_of(line) + 2).unwrap());
            let what = format!("line {line}, column cursor {column}");
            assert_eq!(index(&mut view), row_of(line), "{what}");
            assert_eq!(status_line(&mut view), line, "{what}");
        }
    }
}

#[test]
fn going_to_the_line_of_the_record_shows_its_row() {
    let (mut view, _dir) = wrapped("t.csv", TEXT);
    for line in [2, 4, 5] {
        ok(&mut view, "view.cursor", json!({ "line": line }));
        assert_eq!(index(&mut view), row_of(line));
        assert_eq!(status_line(&mut view), line);
    }
}
