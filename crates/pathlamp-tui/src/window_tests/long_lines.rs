//! A selection by rows whose end is on a row at the edge of a piece of a
//! long line (long-line-layout-cost): the piece is laid out alone when
//! the window does not hold it (`DocView::aside`), and the row still
//! knows that the line goes on beyond the piece, as the whole document's
//! layout does. Selected by rows from the first row of a piece down to
//! the next line, the selection starts at that row, not at the start of
//! the line; from the last row of a piece up to the first line, it ends
//! at that row, not at the end of the line.
//!
//! Turning wrapping off on a one-line file, and the first sideways
//! scroll from its wrapped view, lay each piece out once (release 2,
//! chopped-turn-cost): no more pieces are laid out in the turn than the
//! window holds after it.

use pathlamp_layout::PIECE_BYTES;
use serde_json::{Value, json};

use super::{EventLoop, Size, Viewing, laid_out, ok, temp_file, viewing};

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

/// The source the area's window holds above the screen and below it.
fn beyond_the_screen(view: &mut EventLoop) -> (usize, usize) {
    let area = view.view_mut().area();
    let window = area.window_offsets();
    let text = area.text.as_ref().map_or(0, |source| source.text().len());
    let rows = area.rows.unwrap_or(1);
    let first = &area.layout.lines[area.top];
    let last = &area.layout.lines[(area.top + rows).min(area.layout.lines.len()) - 1];
    let above = first.source.start.offset.saturating_sub(window.start);
    let below = window.end.min(text).saturating_sub(last.source.end.offset);
    (above, below)
}

/// Chopped, a window placed around a screen of a long line's pieces is
/// not kept for a screen of the short lines above them: it would hold
/// those pieces, a screen of rows of 16 KiB, below the screen, and the
/// window holds no more than twice its reach (64 KiB) beyond the screen.
#[test]
fn a_chopped_window_is_not_kept_with_a_screen_of_long_line_pieces_below_it() {
    let short: Vec<String> = (1..=3000).map(|n| format!("short line {n}")).collect();
    let long: String = ('a'..='z').cycle().take(40 * PIECE_BYTES).collect();
    let text = format!("{}\n{long}\n{}\n", short.join("\n"), short.join("\n"));
    let (_tmp, path) = temp_file("chopped.txt", &text);
    let (mut view, _) = viewing(&path, SIZE, false);
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3001}),
    );
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 5}),
    );
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "page", "count": -1}),
    );
    let (above, below) = beyond_the_screen(&mut view);
    let bound = 2 * 64 * 1024 + 4 * PIECE_BYTES;
    assert!(
        above <= bound && below <= bound,
        "{above} bytes above the screen, {below} below, more than {bound}"
    );
}

/// A one-line file of 64 pieces of words, wrapped at [`SIZE`]: the view
/// and the runs of pieces it lays out from now on.
fn one_line_of_64_pieces() -> (tempfile::TempDir, EventLoop, super::Runs) {
    let words = "the quick brown fox jumps over the lazy dog ";
    let long: String = words.repeat(64 * PIECE_BYTES / words.len() + 1);
    let long = &long[..64 * PIECE_BYTES - 1];
    let (tmp, path) = temp_file("one.txt", &format!("{long}\n"));
    let (mut view, runs) = viewing(&path, SIZE, false);
    assert_eq!(view.view_mut().area().blocks, 64);
    runs.take();
    (tmp, view, runs)
}

/// The pieces laid out in a turn are no more than the window holds
/// after it: no piece is laid out twice.
fn assert_laid_out_once(view: &mut EventLoop, runs: &super::Runs, what: &str) {
    let laid = laid_out(runs);
    let window = view.view_mut().area().window();
    assert!(
        laid <= window.len(),
        "{what}: {laid} pieces laid out, the window holds {window:?}"
    );
}

#[test]
fn turning_wrapping_off_on_a_long_line_lays_each_piece_out_once() {
    let (_tmp, mut view, runs) = one_line_of_64_pieces();
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_laid_out_once(&mut view, &runs, "view.wrap off");
}

#[test]
fn the_first_sideways_scroll_of_a_wrapped_long_line_lays_each_piece_out_once() {
    let (_tmp, mut view, runs) = one_line_of_64_pieces();
    ok(&mut view, "view.hscroll", json!({"offset": 10}));
    assert_laid_out_once(&mut view, &runs, "view.hscroll to 10");
}
