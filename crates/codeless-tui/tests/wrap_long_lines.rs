//! Long lines of a source or text document wrap (release 2,
//! wrap-long-lines), on the virtual client through the dispatcher.
//!
//! With the option `view.wrap` true (the default) a line wider than the
//! view is drawn on several rows, the gutter numbering the first only.
//! With it false (`-S`) lines are chopped and `view.hscroll` scrolls
//! them, as before. In a wrapping document `view.hscroll` chops, as in
//! less: an offset above 0 shows every line chopped from that column,
//! and offset 0 wraps them again. `view.wrap` with the cursor outside a
//! table or code block flips the whole document. The cursor, the column
//! cursor, a selection and `y`, and search marks work on a wrapped line.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line. A position is `(line, col)` as
//! `view.cursor` reports it: source line and character, both from 1.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_tui::{Client, EventLoop, Size, Viewing};
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::{Value, json};

const W: u16 = 40;
const H: u16 = 12;

/// 100 columns: `abc…z` repeated.
fn long() -> String {
    ('a'..='z').cycle().take(100).collect()
}

/// 90 columns of digits, `0123456789` repeated.
fn digits() -> String {
    ('0'..='9').cycle().take(90).collect()
}

/// Source lines: 1 the 100 letters, 2 `short`, 3 the 90 digits.
fn text() -> String {
    format!("{}\nshort\n{}\n", long(), digits())
}

/// A viewer on `text` saved as `name`, the recording `clip.copy` in.
fn viewing(text: &str, name: &str) -> (EventLoop, tempfile::TempDir) {
    selecting(text, name, W, H)
}

/// A viewer on `text` saved as `name`, with options set before the
/// document is opened.
fn viewing_with(
    text: &str,
    name: &str,
    options: &[(&str, Value)],
) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = file(name, text);
    let mut session = Session::with_extensions(&[codeless_tui::register]);
    for (option, value) in options {
        session
            .dispatch("config.set", json!({"name": option, "value": value}))
            .unwrap();
    }
    let size = Size {
        width: W,
        height: H,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, tmp)
}

/// The document rows of the screen, trailing blanks off, empty rows
/// below the document left out.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let mut shown: Vec<String> = screen(view)[1..usize::from(H) - 1]
        .iter()
        .map(|row| row.trim_end().to_owned())
        .collect();
    while shown.last().is_some_and(String::is_empty) {
        shown.pop();
    }
    shown
}

fn hscroll(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["hscroll"]
        .as_u64()
        .unwrap()
}

fn cursor_line(view: &mut EventLoop) -> usize {
    num(&ok(view, "view.cursor", json!({})), "line")
}

fn assert_no_row_wider_than_the_view(view: &mut EventLoop) {
    for row in screen(view) {
        assert!(row.chars().count() <= usize::from(W), "{row:?}");
    }
}

fn wrapped() -> Vec<String> {
    let (l, d) = (long(), digits());
    vec![
        l[..40].to_owned(),
        l[40..80].to_owned(),
        l[80..].to_owned(),
        "short".to_owned(),
        d[..40].to_owned(),
        d[40..80].to_owned(),
        d[80..].to_owned(),
    ]
}

fn chopped() -> Vec<String> {
    vec![
        long()[..40].to_owned(),
        "short".to_owned(),
        digits()[..40].to_owned(),
    ]
}

// ---------------------------------------------------------------------
// Criterion 1: wrapping by default.
// ---------------------------------------------------------------------

#[test]
fn a_long_line_of_a_text_file_wraps_by_default() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    assert_eq!(rows(&mut view), wrapped());
    assert_no_row_wider_than_the_view(&mut view);
}

#[test]
fn a_long_comment_in_a_sql_file_wraps() {
    let comment = format!("-- {}", long());
    let (mut view, _tmp) = viewing(&format!("{comment}\nselect 1;\n"), "query.sql");
    assert_eq!(
        rows(&mut view),
        [
            &comment[..40],
            &comment[40..80],
            &comment[80..],
            "select 1;"
        ]
    );
}

#[test]
fn the_gutter_numbers_the_first_row_of_a_wrapped_line_only() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.line_numbers", "value": true}),
    );
    // Three lines: a gutter of one digit and a space; 38 columns of text.
    let (l, d) = (long(), digits());
    assert_eq!(
        rows(&mut view),
        [
            format!("1 {}", &l[..38]),
            format!("  {}", &l[38..76]),
            format!("  {}", &l[76..]),
            "2 short".to_owned(),
            format!("3 {}", &d[..38]),
            format!("  {}", &d[38..76]),
            format!("  {}", &d[76..]),
        ]
    );
    assert_no_row_wider_than_the_view(&mut view);
}

#[test]
fn a_line_too_long_to_highlight_wraps_too() {
    let comment = format!("-- {}", long());
    let (mut view, _tmp) = viewing_with(
        &format!("{comment}\nselect 1;\n"),
        "query.sql",
        &[("source.long_line_threshold", json!(50))],
    );
    assert_eq!(
        rows(&mut view),
        [
            &comment[..40],
            &comment[40..80],
            &comment[80..],
            "select 1;"
        ]
    );
}

#[test]
fn a_markdown_document_is_drawn_as_before() {
    let md = format!("A paragraph of words: {}.\n", long());
    let (mut on, _tmp) = viewing(&md, "doc.md");
    let (mut off, _tmp) = viewing_with(&md, "doc.md", &[("view.wrap", json!(false))]);
    assert_eq!(rows(&mut on), rows(&mut off));
}

// ---------------------------------------------------------------------
// Criterion 3: `view.wrap` false, or `-S`, chops.
// ---------------------------------------------------------------------

#[test]
fn with_the_option_false_from_the_start_lines_are_chopped_and_scroll() {
    let (mut view, _tmp) = viewing_with(&text(), "long.txt", &[("view.wrap", json!(false))]);
    assert_eq!(rows(&mut view), chopped());
    ok(&mut view, "view.hscroll", json!({"count": 30}));
    assert_eq!(rows(&mut view)[0], long()[30..70]);
    ok(&mut view, "view.hscroll", json!({"count": 1000}));
    assert_eq!(hscroll(&mut view), 60, "the 100 columns less the 40 shown");
}

#[test]
fn setting_the_option_false_chops_and_true_wraps_again() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
    assert_eq!(rows(&mut view), chopped());
    ok(
        &mut view,
        "config.set",
        json!({"name": "view.wrap", "value": true}),
    );
    assert_eq!(rows(&mut view), wrapped());
}

// ---------------------------------------------------------------------
// Criterion 4: scrolling sideways in a wrapping document chops.
// ---------------------------------------------------------------------

#[test]
fn hscroll_in_a_wrapping_document_chops_from_the_offset_and_offset_0_wraps_again() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(&mut view, "view.cursor", json!({"line": 3}));
    assert_eq!(cursor_line(&mut view), 3);
    let moved = ok(&mut view, "view.hscroll", json!({"count": 8}));
    assert_eq!(moved["offset"], 8);
    assert_eq!(hscroll(&mut view), 8);
    let shown = rows(&mut view);
    assert_eq!(shown.len(), 3, "one row per line: {shown:#?}");
    assert_eq!(shown[0], long()[8..48]);
    assert_eq!(shown[2], digits()[8..48]);
    assert_no_row_wider_than_the_view(&mut view);
    assert_eq!(cursor_line(&mut view), 3, "the cursor stays on its line");
    ok(&mut view, "view.hscroll", json!({"offset": 0}));
    assert_eq!(hscroll(&mut view), 0);
    assert_eq!(rows(&mut view), wrapped());
    assert_eq!(cursor_line(&mut view), 3, "the cursor stays on its line");
}

#[test]
fn hscroll_in_a_wrapping_document_reaches_the_end_of_the_widest_line() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(&mut view, "view.hscroll", json!({"count": 1000}));
    assert_eq!(hscroll(&mut view), 60, "the 100 columns less the 40 shown");
    assert_eq!(rows(&mut view)[0], long()[60..]);
}

#[test]
fn hscroll_does_not_change_the_wrap_state() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(&mut view, "view.hscroll", json!({"count": 8}));
    ok(&mut view, "view.hscroll", json!({"offset": 0}));
    // Still wrapping: `view.wrap` flips it to chopping.
    let result = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(result["enabled"], false);
    assert_eq!(rows(&mut view), chopped());
}

// ---------------------------------------------------------------------
// Criterion 5: `view.wrap` outside a table or code block.
// ---------------------------------------------------------------------

#[test]
fn view_wrap_outside_a_block_flips_the_whole_document_and_says_so() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(&mut view, "view.cursor", json!({"line": 2}));
    let result = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(result["kind"], "document");
    assert_eq!(result["enabled"], false);
    assert!(result.get("block").is_none(), "{result}");
    assert_eq!(rows(&mut view), chopped());
    let result = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(result["kind"], "document");
    assert_eq!(result["enabled"], true);
    assert_eq!(rows(&mut view), wrapped());
}

#[test]
fn view_wrap_enabled_sets_the_document_s_wrapping() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    let result = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(result["enabled"], false);
    let result = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(result["enabled"], false, "set, not flipped");
    assert_eq!(rows(&mut view), chopped());
    ok(&mut view, "view.wrap", json!({"enabled": true}));
    assert_eq!(rows(&mut view), wrapped());
}

#[test]
fn view_wrap_flips_from_what_the_option_says() {
    let (mut view, _tmp) = viewing_with(&text(), "long.txt", &[("view.wrap", json!(false))]);
    let result = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(result["kind"], "document");
    assert_eq!(result["enabled"], true);
    assert_eq!(rows(&mut view), wrapped());
}

#[test]
fn the_choice_is_kept_for_the_document_shown_not_for_the_next_one() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    ok(&mut view, "view.wrap", json!({"enabled": false}));
    ok(&mut view, "view.cursor", json!({"line": 3}));
    assert_eq!(rows(&mut view), chopped(), "still chopped after a motion");
    let (_tmp, other) = file("other.txt", &text());
    ok(
        &mut view,
        "doc.open",
        json!({"path": other.to_str().unwrap()}),
    );
    assert_eq!(
        rows(&mut view),
        wrapped(),
        "a new document wraps by the option"
    );
}

#[test]
fn view_wrap_outside_a_block_of_markdown_names_the_document() {
    let (mut view, _tmp) = viewing("# Title\n\nplain paragraph\n", "doc.md");
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let before = rows(&mut view);
    let result = ok(&mut view, "view.wrap", json!({}));
    assert_eq!(result["kind"], "document");
    assert!(result.get("block").is_none(), "{result}");
    assert_eq!(rows(&mut view), before, "markdown is laid out as before");
}

// ---------------------------------------------------------------------
// Criterion 6: the cursor, the column cursor, a selection and `y`, and
// search marks on a wrapped line.
// ---------------------------------------------------------------------

#[test]
fn the_column_cursor_on_the_second_row_of_a_wrapped_line_is_exact() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    let t = text();
    assert_eq!(place(&mut view, 1, 50), (1, 50));
    assert_eq!(num(&report(&mut view), "offset"), offset_of(&t, 1, 50));
    // It stands on the second row, in column 10: the row above has the
    // 10th character in that column.
    assert_eq!(cell_of(&mut view, &long()[49..80], 0), (10, 3));
    assert_eq!(go(&mut view, "row", "prev", 1), (1, 10));
}

#[test]
fn the_row_motion_walks_the_rows_of_a_wrapped_line() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    place(&mut view, 1, 10);
    assert_eq!(go(&mut view, "row", "next", 1), (1, 50));
    assert_eq!(go(&mut view, "row", "next", 1), (1, 90));
    assert_eq!(
        go(&mut view, "row", "next", 1),
        (2, 5),
        "the last of `short`"
    );
    assert_eq!(go(&mut view, "row", "prev", 1), (1, 90));
}

#[test]
fn a_char_motion_crosses_the_row_break_on_the_same_line() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    place(&mut view, 1, 40);
    assert_eq!(next(&mut view, "char"), (1, 41));
    assert_eq!(prev(&mut view, "char"), (1, 40));
}

#[test]
fn a_selection_across_the_row_break_is_the_source_slice_and_marks_both_rows() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    set(&mut view, 30, 60);
    assert_eq!(selected(&mut view).unwrap(), long()[30..60]);
    let marked = highlight(&view, W, H);
    let expected: Vec<Cell> = (31..=40)
        .map(|x| (x, 2))
        .chain((1..=20).map(|x| (x, 3)))
        .collect();
    assert_eq!(marked, expected);
}

#[test]
fn a_line_selection_over_the_rows_of_a_wrapped_line_yanks_the_source_line() {
    // A line, when selecting, is a row as drawn (P48): the first row
    // alone is its piece of the line; the three rows are the line.
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    place(&mut view, 1, 1);
    ok(&mut view, "sel.start", json!({"mode": "line"}));
    assert_eq!(selected(&mut view).unwrap(), long()[..40]);
    go(&mut view, "row", "next", 2);
    ok(&mut view, "sel.yank", json!({"target": "selection"}));
    let copies = copied();
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].trim_end_matches('\n'), long());
}

#[test]
fn y_copies_a_char_selection_over_the_row_break() {
    let (mut view, _tmp) = viewing(&text(), "long.txt");
    place(&mut view, 1, 35);
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    place(&mut view, 1, 45);
    key(&mut view, "y");
    let copies = copied();
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0], long()[34..45]);
}

#[test]
fn a_search_match_across_the_row_break_is_marked_on_both_rows() {
    let line = format!("{}NEEDLE{}", "a".repeat(37), "b".repeat(30));
    let (mut view, _tmp) = viewing(&format!("{line}\n"), "edge.txt");
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({"action": "insert", "text": "NEEDLE"}),
    );
    key(&mut view, "enter");
    assert_eq!(rows(&mut view)[..2], [&line[..40], &line[40..]]);
    let marked = highlight(&view, W, H);
    assert_eq!(marked, [(38, 2), (39, 2), (40, 2), (1, 3), (2, 3), (3, 3)]);
}
