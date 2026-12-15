//! A selection by rows whose end is on a row at the edge of a piece of a
//! long line (long-line-layout-cost): the piece is laid out alone when
//! the window does not hold it (`DocView::aside`), and the row still
//! knows that the line goes on beyond the piece, as the whole document's
//! layout does. Selected by rows from the first row of a piece down to
//! the next line, the selection starts at that row, not at the start of
//! the line; from the last row of a piece up to the first line, it ends
//! at that row, not at the end of the line.

use pathlamp_layout::PIECE_BYTES;
use serde_json::{Value, json};

use super::{EventLoop, Size, Viewing, ok, temp_file, viewing};

const SIZE: Size = Size {
    width: 40,
    height: 12,
};

/// `first`, a line of four pieces of letters, and `last`.
fn text() -> String {
    let long: String = ('a'..='z').cycle().take(4 * PIECE_BYTES - 100).collect();
    format!("first\n{long}\nlast\n")
}

/// The windowed view and one of the whole document of `path`.
fn views(path: &std::path::Path) -> (EventLoop, EventLoop) {
    let (windowed, _) = viewing(path, SIZE, false);
    let (mut whole, _) = viewing(path, SIZE, false);
    let area = whole.view_mut().area_mut();
    let width = u16::try_from(area.width).unwrap();
    area.rows = None;
    area.lay_out(Some(width));
    (windowed, whole)
}

/// `steps` dispatched to both views; `sel.get` of each.
fn selected(steps: &[(&str, Value)]) -> (Value, Value) {
    let (_tmp, path) = temp_file("long.txt", &text());
    let (mut windowed, mut whole) = views(&path);
    for (method, params) in steps {
        ok(&mut windowed, method, params.clone());
        ok(&mut whole, method, params.clone());
    }
    let got = ok(&mut windowed, "sel.get", json!({}));
    let want = ok(&mut whole, "sel.get", json!({}));
    (got, want)
}

/// The offset of character `col` (from 1) of the long line.
fn offset(col: usize) -> usize {
    "first\n".len() + col - 1
}

#[test]
fn a_selection_by_rows_down_from_the_first_row_of_a_piece_starts_at_that_row() {
    let col = 2 * PIECE_BYTES + 1;
    let (got, want) = selected(&[
        ("view.cursor", json!({"line": 2, "col": col})),
        ("sel.start", json!({"mode": "line"})),
        ("view.goto", json!({"target": "line", "value": 3})),
    ]);
    assert_eq!(got["range"], want["range"]);
    assert_eq!(got["range"]["start"]["offset"], json!(offset(col)));
}

#[test]
fn a_selection_by_rows_up_from_the_last_row_of_a_piece_ends_at_that_row() {
    let col = 3 * PIECE_BYTES;
    let (got, want) = selected(&[
        ("view.cursor", json!({"line": 2, "col": col})),
        ("sel.start", json!({"mode": "line"})),
        ("view.goto", json!({"target": "line", "value": 1})),
    ]);
    assert_eq!(got["range"], want["range"]);
    assert_eq!(got["range"]["end"]["offset"], json!(offset(col) + 1));
}

/// The column cursor placed far into a long line, on a piece beyond the
/// ones the window holds around the line's first row, lands on that
/// character, as in the whole document's layout.
#[test]
fn the_column_cursor_placed_far_into_a_long_line_lands_on_its_character() {
    let (_tmp, path) = temp_file("long.txt", &text());
    let (mut windowed, mut whole) = views(&path);
    let col = 4 * PIECE_BYTES - 150;
    let place = json!({"line": 2, "col": col});
    let got = ok(&mut windowed, "view.cursor", place.clone());
    let want = ok(&mut whole, "view.cursor", place);
    assert_eq!(got, want);
    assert_eq!(got["col"], json!(col));
    let got = ok(&mut windowed, "view.info", json!({}));
    let want = ok(&mut whole, "view.info", json!({}));
    assert_eq!(got, want);
}
