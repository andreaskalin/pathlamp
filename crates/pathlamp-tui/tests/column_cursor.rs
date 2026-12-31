//! `view.column` and `view.cursor col` on the virtual client: a column
//! cursor that stands on one unit of the cursor line, is painted
//! reversed over its cells, and keeps its display column (sticky) when
//! the cursor line moves.
//!
//! Conventions, as the architecture fixes them: `col` is 1-based and
//! counts Unicode scalar values of the source line; `offset` is a byte
//! offset into the document's text; `line` is a source line from 1.
//! Cells are 1-based `(column, row)` as for the mouse; row 1 is the
//! breadcrumbs bar and the last row the status line, so document rows
//! are 2 to height - 1 (both bars are drawn reversed whatever happens).

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::{Value, json};

/// Source lines (from 1): 1 `see **bold** end`, 2 blank, 3 `日本 é`,
/// 4 blank, 5 `éx y` (the e with a combining accent), 6 blank,
/// 7 `- item one`, 8 blank, 9 `# Head`, 10 blank, 11 the fence,
/// 12 `ab`, 13 `cd`, 14 the closing fence, 15 blank, 16 `| a | b |`,
/// 17 the rule, 18 `| 日 | c |`.
const DOC: &str = "see **bold** end\n\n日本 é\n\ne\u{301}x y\n\n- item one\n\n# Head\n\n```\nab\ncd\n```\n\n| a | b |\n|---|---|\n| 日 | c |\n";
const W: u16 = 40;
const H: u16 = 24;

/// Plain text, one layout line per source line, short enough to fit the
/// screen so that `view.scroll unit=line` walks the cursor line by line.
/// Lines (from 1): `0123456789`, `ab`, blank, `abcdefghij`, `xyz`,
/// `日本語日本`, `0123456789`.
const LINES: &str = "0123456789\nab\n\nabcdefghij\nxyz\n日本語日本\n0123456789\n";

fn doc_view() -> (EventLoop, tempfile::TempDir) {
    selecting(DOC, "doc.md", W, H)
}

fn lines_view() -> (EventLoop, tempfile::TempDir) {
    selecting(LINES, "lines.txt", 40, 12)
}

fn column(view: &mut EventLoop, enabled: Option<bool>) -> Value {
    match enabled {
        Some(enabled) => ok(view, "view.column", json!({ "enabled": enabled })),
        None => ok(view, "view.column", json!({})),
    }
}

fn place(view: &mut EventLoop, line: usize, col: usize) -> Value {
    ok(view, "view.cursor", json!({ "line": line, "col": col }))
}

fn report(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

fn goto_line(view: &mut EventLoop, line: usize) {
    ok(
        view,
        "view.goto",
        json!({ "target": "line", "value": line }),
    );
}

fn down(view: &mut EventLoop) {
    ok(view, "view.scroll", json!({ "unit": "line", "count": 1 }));
}

fn up(view: &mut EventLoop) {
    ok(view, "view.scroll", json!({ "unit": "line", "count": -1 }));
}

fn num(value: &Value, key: &str) -> usize {
    usize::try_from(
        value[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key} in {value}")),
    )
    .unwrap()
}

/// `(line, col, offset)` of a `view.cursor` or `view.column` result.
fn at(value: &Value) -> (usize, usize, usize) {
    (num(value, "line"), num(value, "col"), num(value, "offset"))
}

/// The byte offset at which source line `line` (from 1) starts.
fn line_start(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum()
}

/// The offset of the `col`th character (from 1) of source line `line`.
fn offset_of(text: &str, line: usize, col: usize) -> usize {
    let start = line_start(text, line);
    start
        + text[start..]
            .char_indices()
            .nth(col - 1)
            .map(|(i, _)| i)
            .unwrap()
}

fn lit(view: &EventLoop, width: u16, height: u16) -> Vec<(u16, u16)> {
    highlight(view, width, height)
}

/// Every cell of the document rows that shows source offset `offset`.
fn showing(view: &mut EventLoop, offset: usize, width: u16, height: u16) -> Vec<(u16, u16)> {
    let mut cells = Vec::new();
    for y in 2..height {
        for x in 1..=width {
            if source_offset(view.view_mut(), x, y) == Some(offset) {
                cells.push((x, y));
            }
        }
    }
    cells
}

fn no_key(value: &Value, key: &str) -> bool {
    value.get(key).is_none_or(Value::is_null)
}

// ---- turning it on and off -------------------------------------------

#[test]
fn turning_the_column_on_stands_on_the_first_character_of_the_cursor_line() {
    let (mut view, _tmp) = doc_view();
    let got = column(&mut view, Some(true));
    assert_eq!(got["enabled"], true);
    assert_eq!(at(&got), (1, 1, 0));
    assert_eq!(lit(&view, W, H), vec![(1, 2)]);
}

#[test]
fn the_first_character_drawn_is_not_markup_a_marker_or_a_hash() {
    let (mut view, _tmp) = selecting("**bold** text\n\n- item one\n\n# Head\n", "doc.md", 40, 12);
    let text = "**bold** text\n\n- item one\n\n# Head\n";
    let got = column(&mut view, Some(true));
    assert_eq!(at(&got), (1, 3, 2), "the b, not the first star");
    assert_eq!(lit(&view, 40, 12), vec![(1, 2)]);
    assert!(screen(&mut view)[1].starts_with("bold text"));
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let got = report(&mut view);
    assert_eq!(at(&got), (3, 3, offset_of(text, 3, 3)));
    ok(&mut view, "view.cursor", json!({"line": 5}));
    assert_eq!(at(&report(&mut view)), (5, 3, offset_of(text, 5, 3)));
}

#[test]
fn omitted_enabled_toggles_and_a_column_that_is_off_reports_only_enabled() {
    let (mut view, _tmp) = doc_view();
    let off = column(&mut view, Some(false));
    assert_eq!(off["enabled"], false);
    for key in ["line", "col", "offset"] {
        assert!(no_key(&off, key), "{key} in {off}");
    }
    let on = column(&mut view, None);
    assert_eq!(on["enabled"], true);
    assert_eq!(at(&on), (1, 1, 0));
    let toggled_off = column(&mut view, None);
    assert_eq!(toggled_off["enabled"], false);
    assert!(no_key(&toggled_off, "col"));
    assert_eq!(column(&mut view, None)["enabled"], true);
}

#[test]
fn turning_the_column_off_clears_a_selection() {
    let (mut view, _tmp) = doc_view();
    column(&mut view, Some(true));
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    assert!(selected(&mut view).is_some());
    let off = column(&mut view, Some(false));
    assert_eq!(off["enabled"], false);
    assert_eq!(selected(&mut view), None);
    assert_eq!(lit(&view, W, H), vec![]);
}

#[test]
fn turning_it_off_when_there_is_no_selection_is_not_an_error() {
    let (mut view, _tmp) = doc_view();
    assert_eq!(column(&mut view, Some(false))["enabled"], false);
    assert_eq!(column(&mut view, Some(false))["enabled"], false);
    assert_eq!(selected(&mut view), None);
}

// ---- view.cursor col --------------------------------------------------

#[test]
fn view_cursor_with_a_col_places_the_cursor_and_turns_the_column_on() {
    let (mut view, _tmp) = doc_view();
    let got = place(&mut view, 1, 7);
    assert_eq!(at(&got), (1, 7, 6));
    assert_eq!(doc_text(&mut view, 6, 7), "b");
    assert_eq!(report(&mut view)["col"], 7);
    // It is on: a toggle turns it off.
    assert_eq!(column(&mut view, None)["enabled"], false);
}

#[test]
fn view_cursor_with_a_col_also_moves_the_cursor_line() {
    let (mut view, _tmp) = doc_view();
    let got = place(&mut view, 3, 2);
    assert_eq!(at(&got), (3, 2, 21));
    assert_eq!(doc_text(&mut view, 21, 24), "本");
    assert_eq!(got["index"], 2, "the layout line, from 0");
}

#[test]
fn a_col_counts_characters_not_bytes_or_cells() {
    let (mut view, _tmp) = doc_view();
    // 日 本 space é: characters 1 2 3 4, bytes 3 3 1 2, cells 2 2 1 1.
    assert_eq!(at(&place(&mut view, 3, 1)), (3, 1, 18));
    assert_eq!(at(&place(&mut view, 3, 2)), (3, 2, 21));
    assert_eq!(at(&place(&mut view, 3, 4)), (3, 4, 25));
    assert_eq!(doc_text(&mut view, 25, 27), "é");
}

#[test]
fn a_col_on_markup_is_the_nearest_drawn_character() {
    let (mut view, _tmp) = doc_view();
    // `see **bold** end`: the stars are characters 5, 6, 11 and 12; the
    // space before them is character 4, the b is 7, the d is 10 and the
    // space after is 13.
    assert_eq!(
        at(&place(&mut view, 1, 5)),
        (1, 4, 3),
        "left star: the space"
    );
    assert_eq!(at(&place(&mut view, 1, 6)), (1, 7, 6), "right star: the b");
    assert_eq!(at(&place(&mut view, 1, 11)), (1, 10, 9), "left star: the d");
    assert_eq!(
        at(&place(&mut view, 1, 12)),
        (1, 13, 12),
        "right star: the space"
    );
}

#[test]
fn markup_at_the_start_of_a_line_has_only_the_character_after_it_to_land_on() {
    let (mut view, _tmp) = selecting("**bold** text\n", "doc.md", 40, 12);
    assert_eq!(at(&place(&mut view, 1, 1)), (1, 3, 2));
    assert_eq!(at(&place(&mut view, 1, 2)), (1, 3, 2));
}

#[test]
fn a_col_past_the_end_of_the_line_is_the_last_character_drawn() {
    let (mut view, _tmp) = doc_view();
    assert_eq!(at(&place(&mut view, 1, 999)), (1, 16, 15));
    assert_eq!(doc_text(&mut view, 15, 16), "d");
    assert_eq!(lit(&view, W, H), vec![(12, 2)]);
}

#[test]
fn a_col_in_the_middle_of_a_combining_sequence_is_the_whole_cluster() {
    let (mut view, _tmp) = doc_view();
    // Line 5: e, U+0301, x, space, y. The cluster is characters 1 and 2.
    let start = line_start(DOC, 5);
    assert_eq!(at(&place(&mut view, 5, 1)), (5, 1, start));
    assert_eq!(at(&place(&mut view, 5, 2)), (5, 1, start));
    assert_eq!(at(&place(&mut view, 5, 3)), (5, 3, start + 3));
}

#[test]
fn a_col_in_a_table_row_lands_on_the_cell_text() {
    let (mut view, _tmp) = doc_view();
    // `| 日 | c |`: the pipe and the padding before 日 draw no source.
    let start = line_start(DOC, 18);
    assert_eq!(at(&place(&mut view, 18, 1)), (18, 3, start + 2));
    assert_eq!(at(&place(&mut view, 18, 3)), (18, 3, start + 2));
    assert_eq!(at(&place(&mut view, 18, 7)), (18, 7, offset_of(DOC, 18, 7)));
}

#[test]
fn a_col_agrees_with_the_document_text() {
    let (mut view, _tmp) = doc_view();
    for (line, col) in [(1, 12), (3, 4), (5, 3), (9, 5), (12, 2), (18, 3)] {
        let (l, c, offset) = at(&place(&mut view, line, col));
        assert_eq!(l, line);
        let start = line_start(DOC, l);
        assert_eq!(
            DOC[start..offset].chars().count() + 1,
            c,
            "line {line} col {col}"
        );
        assert!(DOC.is_char_boundary(offset));
        let shown = DOC[offset..].chars().next().unwrap();
        let got = doc_text(&mut view, offset, offset + shown.len_utf8());
        assert_eq!(got, shown.to_string());
    }
}

// ---- lines with nothing drawn ----------------------------------------

#[test]
fn a_line_with_nothing_drawn_has_no_column_and_only_an_empty_one_shows_the_cursor() {
    let (mut view, _tmp) = doc_view();
    column(&mut view, Some(true));
    // Blank lines show the cursor as the first cell of their row (P48);
    // both fences of the code block and the table's rule show nothing.
    let cells = [
        (2, vec![(1, 3)]),
        (4, vec![(1, 5)]),
        (11, vec![]),
        (14, vec![]),
        (17, vec![]),
    ];
    for (line, cell) in cells {
        let moved = ok(&mut view, "view.cursor", json!({ "line": line }));
        assert_eq!(
            at(&moved),
            (line, 1, line_start(DOC, line)),
            "line {line} shows no character"
        );
        assert_eq!(lit(&view, W, H), cell, "line {line}");
        let asked = place(&mut view, line, 5);
        assert_eq!(at(&asked), (line, 1, line_start(DOC, line)), "line {line}");
        assert_eq!(lit(&view, W, H), cell, "line {line}");
    }
}

// ---- painting ---------------------------------------------------------

#[test]
fn a_narrow_character_is_one_reversed_cell() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 7);
    assert!(screen(&mut view)[1].starts_with("see bold end"));
    assert_eq!(lit(&view, W, H), vec![(5, 2)]);
    assert_eq!(showing(&mut view, 6, W, H), vec![(5, 2)]);
}

#[test]
fn a_wide_character_is_two_reversed_cells() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 3, 2);
    assert!(screen(&mut view)[3].starts_with("日本 é"));
    assert_eq!(lit(&view, W, H), vec![(3, 4), (4, 4)]);
    place(&mut view, 3, 1);
    assert_eq!(lit(&view, W, H), vec![(1, 4), (2, 4)]);
    place(&mut view, 3, 4);
    assert_eq!(lit(&view, W, H), vec![(6, 4)]);
}

#[test]
fn a_combining_sequence_is_reversed_as_one_whole_cluster() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 5, 1);
    assert!(screen(&mut view)[5].starts_with("e\u{301}x y"));
    assert_eq!(lit(&view, W, H), vec![(1, 6)]);
    place(&mut view, 5, 2);
    assert_eq!(lit(&view, W, H), vec![(1, 6)]);
    place(&mut view, 5, 3);
    assert_eq!(lit(&view, W, H), vec![(2, 6)]);
}

#[test]
fn the_cursor_in_a_numbered_code_block_is_on_the_code_not_the_gutter() {
    let (mut view, _tmp) = doc_view();
    toggle(&mut view, "view.code_line_numbers");
    assert!(screen(&mut view)[13].starts_with("│ 1 ab"));
    place(&mut view, 12, 2);
    assert_eq!(lit(&view, W, H), vec![(6, 14)]);
    place(&mut view, 13, 1);
    assert_eq!(lit(&view, W, H), vec![(5, 15)]);
    // The gutter's digit is not source: a col cannot reach it.
    assert_eq!(at(&place(&mut view, 13, 1)).1, 1);
}

#[test]
fn the_cursor_in_a_code_block_without_numbers_is_on_the_code() {
    let (mut view, _tmp) = doc_view();
    assert!(screen(&mut view)[13].starts_with("│ ab"));
    let (_, _, offset) = at(&place(&mut view, 12, 2));
    assert_eq!(doc_text(&mut view, offset, offset + 1), "b");
    let cells = showing(&mut view, offset, W, H);
    assert_eq!(cells.len(), 1);
    assert_eq!(lit(&view, W, H), cells);
    assert_eq!(cells[0].1, 14);
}

#[test]
fn the_cursor_in_a_table_cell_is_reversed_over_its_unit() {
    let (mut view, _tmp) = doc_view();
    assert!(screen(&mut view)[19].starts_with(" 日 │ c"));
    place(&mut view, 18, 3);
    assert_eq!(lit(&view, W, H), vec![(2, 20), (3, 20)]);
    place(&mut view, 18, 7);
    assert_eq!(lit(&view, W, H), vec![(7, 20)]);
    place(&mut view, 16, 3);
    assert_eq!(lit(&view, W, H), vec![(2, 18)]);
}

#[test]
fn moving_the_cursor_moves_the_reversed_cells_and_leaves_none_behind() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 7);
    assert_eq!(lit(&view, W, H), vec![(5, 2)]);
    place(&mut view, 3, 2);
    assert_eq!(lit(&view, W, H), vec![(3, 4), (4, 4)]);
    column(&mut view, Some(false));
    assert_eq!(lit(&view, W, H), vec![]);
}

#[test]
fn the_cursor_still_shows_on_a_search_mark() {
    let (mut view, _tmp) = selecting("alpha beta gamma\n", "doc.md", 40, 12);
    ok(&mut view, "search.start", json!({"pattern": "beta"}));
    assert!(
        highlighted(&view, (7, 2)) && highlighted(&view, (10, 2)),
        "the mark"
    );
    place(&mut view, 1, 8);
    let style = |x: u16| view.front_end().style_at(x - 1, 1).unwrap();
    assert!(highlighted(&view, (8, 2)));
    assert_ne!(
        style(8),
        style(7),
        "the cursor cell differs from the mark around it"
    );
    assert_ne!(style(8), style(9));
    assert_eq!(style(7), style(9));
}

// ---- sticky column ----------------------------------------------------

fn walk(view: &mut EventLoop, step: fn(&mut EventLoop), expected: &[(usize, usize)]) {
    for &(line, col) in expected {
        step(view);
        let got = report(view);
        assert_eq!(
            (num(&got, "line"), num(&got, "col")),
            (line, col),
            "after a step: {got}"
        );
        assert_eq!(got["index"], line - 1);
        let (_, _, offset) = at(&got);
        assert_eq!(offset, offset_of_or_start(line, col));
    }
}

fn offset_of_or_start(line: usize, col: usize) -> usize {
    offset_of(LINES, line, col)
}

#[test]
fn j_and_k_over_lines_of_different_lengths_return_to_the_column_they_started_from() {
    let (mut view, _tmp) = lines_view();
    // Display column 7: the 8 of the first line.
    assert_eq!(at(&place(&mut view, 1, 8)), (1, 8, 7));
    walk(
        &mut view,
        down,
        &[
            (2, 2), // `ab`: the nearest unit left of the column
            (3, 1), // blank: no column
            (4, 8), // back at the column
            (5, 3), // `xyz`
            (6, 4), // `日本語日本`: display columns 6 and 7 are the fourth
            (7, 8),
        ],
    );
    walk(
        &mut view,
        up,
        &[(6, 4), (5, 3), (4, 8), (3, 1), (2, 2), (1, 8)],
    );
}

#[test]
fn the_reversed_cells_follow_the_sticky_column_down_the_lines() {
    let (mut view, _tmp) = lines_view();
    place(&mut view, 1, 8);
    assert_eq!(lit(&view, 40, 12), vec![(8, 2)]);
    down(&mut view);
    assert_eq!(lit(&view, 40, 12), vec![(2, 3)]);
    down(&mut view);
    assert_eq!(lit(&view, 40, 12), vec![(1, 4)], "the blank line (P48)");
    down(&mut view);
    assert_eq!(lit(&view, 40, 12), vec![(8, 5)]);
    down(&mut view);
    down(&mut view);
    assert_eq!(lit(&view, 40, 12), vec![(7, 7), (8, 7)]);
}

#[test]
fn view_goto_and_view_cursor_with_a_line_keep_the_sticky_column_too() {
    let (mut view, _tmp) = lines_view();
    place(&mut view, 1, 8);
    goto_line(&mut view, 4);
    assert_eq!(at(&report(&mut view)).1, 8);
    ok(&mut view, "view.cursor", json!({"line": 5}));
    assert_eq!(at(&report(&mut view)).1, 3);
    goto_line(&mut view, 2);
    assert_eq!(at(&report(&mut view)).1, 2);
    ok(&mut view, "view.cursor", json!({"line": 7}));
    assert_eq!(at(&report(&mut view)).1, 8);
}

#[test]
fn placing_with_a_col_sets_a_new_sticky_column() {
    let (mut view, _tmp) = lines_view();
    place(&mut view, 1, 8);
    place(&mut view, 4, 3);
    goto_line(&mut view, 5);
    assert_eq!(at(&report(&mut view)).1, 3);
    goto_line(&mut view, 6);
    assert_eq!(
        at(&report(&mut view)).1,
        2,
        "display column 2 is inside the second wide character"
    );
}

#[test]
fn a_column_in_the_middle_of_a_wide_character_takes_that_character() {
    let (mut view, _tmp) = lines_view();
    // Display column 5 is the second cell of 語, the third character.
    place(&mut view, 1, 6);
    goto_line(&mut view, 6);
    let got = report(&mut view);
    assert_eq!(at(&got).1, 3);
    assert_eq!(lit(&view, 40, 12), vec![(5, 7), (6, 7)]);
}

#[test]
fn a_column_left_of_the_first_unit_takes_the_first_one() {
    let (mut view, _tmp) = selecting("abc\n\n- ab\n", "doc.md", 40, 12);
    place(&mut view, 1, 1);
    goto_line(&mut view, 3);
    // The list marker is no place for the cursor; `a` is the first unit.
    assert_eq!(at(&report(&mut view)), (3, 3, 7));
    assert_eq!(lit(&view, 40, 12), vec![(3, 4)]);
}

/// `aaaa bbbb cccc dddd eeee ffff gggg` wraps at 20 columns after
/// `dddd`; the next paragraph is a line of 25 x that wraps after 20.
const WRAPPED: &str = "aaaa bbbb cccc dddd eeee ffff gggg\n\nxxxxxxxxxxxxxxxxxxxxxxxxx\n\nshort\n";

fn wrapped() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(WRAPPED, "w.md", 20, 12);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "aaaa bbbb cccc dddd");
    assert_eq!(rows[2], "eeee ffff gggg");
    assert_eq!(rows[4], "xxxxxxxxxxxxxxxxxxxx");
    assert_eq!(rows[5], "xxxxx");
    (view, tmp)
}

#[test]
fn on_a_wrapped_line_the_cursor_may_be_on_any_of_its_rows() {
    let (mut view, _tmp) = wrapped();
    // Character 27 is the second f; it is drawn on the second row.
    let got = place(&mut view, 1, 27);
    assert_eq!(at(&got), (1, 27, 26));
    assert_eq!(got["index"], 1, "the layout line the f is on");
    assert_eq!(lit(&view, 20, 12), vec![(7, 3)]);
}

#[test]
fn the_cursor_line_of_a_wrapped_line_is_still_the_source_line_whichever_row() {
    let (mut view, _tmp) = wrapped();
    place(&mut view, 1, 27);
    up(&mut view);
    let got = report(&mut view);
    assert_eq!(got["index"], 0);
    assert_eq!(at(&got), (1, 7, 6), "display column 6 of the first row");
    assert_eq!(lit(&view, 20, 12), vec![(7, 2)]);
    down(&mut view);
    let got = report(&mut view);
    assert_eq!(got["index"], 1);
    assert_eq!(at(&got), (1, 27, 26));
}

#[test]
fn the_sticky_column_survives_a_trip_over_wrapped_lines() {
    let (mut view, _tmp) = wrapped();
    place(&mut view, 1, 27);
    // The next paragraph, first row: display column 6 is the 7th x.
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let got = report(&mut view);
    assert_eq!(got["index"], 3);
    assert_eq!(at(&got), (3, 7, line_start(WRAPPED, 3) + 6));
    assert_eq!(lit(&view, 20, 12), vec![(7, 5)]);
    ok(&mut view, "view.cursor", json!({"line": 5}));
    assert_eq!(
        at(&report(&mut view)),
        (5, 5, line_start(WRAPPED, 5) + 4),
        "short: the nearest to the left"
    );
    ok(&mut view, "view.cursor", json!({"line": 1}));
    let got = report(&mut view);
    assert_eq!(
        got["index"], 0,
        "view.cursor with a line goes to the first row of the source line"
    );
    assert_eq!(at(&got), (1, 7, 6));
}

#[test]
fn a_wrapped_second_row_is_reached_with_the_sticky_column_from_below() {
    let (mut view, _tmp) = wrapped();
    place(&mut view, 5, 3); // `short`, display column 2
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -2}),
    );
    // Two layout lines up (over the blank one): the second row of the x.
    let got = report(&mut view);
    assert_eq!(got["index"], 4);
    assert_eq!(at(&got), (3, 23, line_start(WRAPPED, 3) + 22));
    assert_eq!(lit(&view, 20, 12), vec![(3, 6)]);
}

// ---- off: nothing changes ---------------------------------------------

#[test]
fn view_cursor_reports_only_line_and_index_while_the_column_is_off() {
    let (mut view, _tmp) = doc_view();
    let got = ok(&mut view, "view.cursor", json!({"line": 3}));
    assert_eq!(keys_of(&got), ["index", "line"]);
    place(&mut view, 3, 2);
    column(&mut view, Some(false));
    let got = ok(&mut view, "view.cursor", json!({"line": 3}));
    assert_eq!(keys_of(&got), ["index", "line"]);
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    keys
}

/// The screen without its status row, which shows the path of the
/// viewer's own scratch file and so differs between two viewers.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.pop();
    rows
}

#[test]
fn with_the_column_off_the_render_and_the_cursor_are_what_they_were() {
    let moves = |view: &mut EventLoop| -> (Vec<String>, Value, Vec<(u16, u16)>) {
        for line in [3, 5, 12, 18, 7] {
            ok(view, "view.cursor", json!({"line": line}));
        }
        goto_line(view, 9);
        down(view);
        (rows(view), report(view), lit(view, W, H))
    };
    let (mut plain, _tmp) = doc_view();
    let baseline = moves(&mut plain);

    // The column was on and went off again before the same moves.
    let (mut used, _tmp) = doc_view();
    place(&mut used, 3, 2);
    column(&mut used, Some(true));
    column(&mut used, Some(false));
    assert_eq!(moves(&mut used), baseline);

    // Turned on, moved about and turned off just before the last look.
    let (mut late, _tmp) = doc_view();
    for line in [3, 5, 12, 18, 7] {
        ok(&mut late, "view.cursor", json!({"line": line}));
    }
    goto_line(&mut late, 9);
    down(&mut late);
    column(&mut late, Some(true));
    place(&mut late, 5, 2);
    column(&mut late, Some(false));
    ok(&mut late, "view.cursor", json!({"line": 9}));
    down(&mut late);
    assert_eq!(
        (rows(&mut late), report(&mut late), lit(&late, W, H)),
        baseline
    );
    // The moves end on an empty line, whose cursor line is one reversed cell.
    assert_eq!(baseline.2, vec![(1, 12)]);
}
