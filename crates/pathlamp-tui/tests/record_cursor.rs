//! The column cursor in the record view (`view.record`, `view.column`):
//! it stands on the record's values only, never on a label or the
//! separator, is painted on the value's cell, moves over the values and
//! the record's lines drawn, and never leaves the record.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line. The record view draws one record line
//! per field from the first document row, `label │ value`, the labels
//! padded to the longest (`name`): every value starts at cell column 7
//! from 0, the 8th from 1. Cells here are 1-based `(column, row)` as for
//! the mouse; the first document row is row 2.
//!
//! Source lines (from 1): 1 `intro`, 2 blank, 3 the header
//! `| name | city | age |`, 4 the divider, 5 `| Alice | Stockholm | 42 |`,
//! 6 `| Bob | Oslo | 7 |`, 7 blank, 8 `tail`. A position is
//! `(line, col, offset)` as `view.cursor` reports it: `col` counts the
//! characters of the source line from 1, `offset` is a byte offset.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::{Value, json};

const FIXTURE: &str = "intro\n\n| name | city | age |\n|---|---|---|\n| Alice | Stockholm | 42 |\n| Bob | Oslo | 7 |\n\ntail\n";
const W: u16 = 40;
const H: u16 = 12;

/// The header's line, the divider's and the two body rows'.
const HEADER: usize = 3;
const DIVIDER: usize = 4;
const ALICE: usize = 5;
const BOB: usize = 6;

type Pos = (usize, usize, usize);

/// The byte offset of the `col`th character (from 1) of source line
/// `line` of the fixture.
fn offset_of(line: usize, col: usize) -> usize {
    let start: usize = FIXTURE
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    start
        + FIXTURE[start..]
            .char_indices()
            .nth(col - 1)
            .map(|(i, _)| i)
            .unwrap()
}

/// The position of the `col`th character of source line `line`.
fn src(line: usize, col: usize) -> Pos {
    (line, col, offset_of(line, col))
}

/// The cell of the `index`th character (from 0) of the value on record
/// line `field` (from 0: `name`, `city`, `age`).
fn value_cell(field: u16, index: u16) -> Cell {
    (8 + index, 2 + field)
}

/// A viewer `height` rows high in the vi profile, its cursor on source
/// line `line`, the record view on.
fn record_view_sized(line: usize, height: u16) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(FIXTURE, "doc.md", W, height);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": line}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    (view, tmp)
}

fn record_view(line: usize) -> (EventLoop, tempfile::TempDir) {
    record_view_sized(line, H)
}

fn column_on(view: &mut EventLoop) -> Value {
    ok(view, "view.column", json!({"enabled": true}))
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
fn at(value: &Value) -> Pos {
    (num(value, "line"), num(value, "col"), num(value, "offset"))
}

/// Where the column cursor stands.
fn here(view: &mut EventLoop) -> Pos {
    at(&ok(view, "view.cursor", json!({})))
}

/// The cells painted with the `cursor` overlay (reversed) in the
/// document rows.
fn lit(view: &EventLoop, height: u16) -> Vec<Cell> {
    highlight(view, W, height)
}

fn shown(view: &mut EventLoop) -> String {
    screen(view).join("\n")
}

// ---- turning it on ----------------------------------------------------

#[test]
fn turned_on_in_a_rows_record_it_stands_on_the_first_character_of_the_first_value() {
    let (mut view, _tmp) = record_view(ALICE);
    let rows = screen(&mut view);
    assert!(rows[1].starts_with("name │ Alice"), "{rows:#?}");
    let got = column_on(&mut view);
    assert_eq!(got["enabled"], true);
    assert_eq!(at(&got), src(ALICE, 3), "`A` of `Alice`");
    assert_eq!(here(&mut view), src(ALICE, 3));
    assert_eq!(
        lit(&view, H),
        vec![value_cell(0, 0)],
        "the cursor overlay on `A` only: {rows:#?}"
    );
}

#[test]
fn turned_on_in_the_second_rows_record_it_stands_on_that_rows_first_value() {
    let (mut view, _tmp) = record_view(BOB);
    assert!(shown(&mut view).contains("name │ Bob"));
    assert_eq!(at(&column_on(&mut view)), src(BOB, 3), "`B` of `Bob`");
    assert_eq!(lit(&view, H), vec![value_cell(0, 0)]);
}

#[test]
fn in_the_headers_record_from_the_header_line_it_stands_on_the_value_not_the_label() {
    let (mut view, _tmp) = record_view(HEADER);
    let rows = screen(&mut view);
    assert!(rows[1].starts_with("name │ name"), "{rows:#?}");
    assert_eq!(at(&column_on(&mut view)), src(HEADER, 3), "`n` of `name`");
    assert_eq!(
        lit(&view, H),
        vec![value_cell(0, 0)],
        "on the value's cell (column 7 from 0), not the label's (column 0): {rows:#?}"
    );
}

#[test]
fn in_the_headers_record_from_the_divider_it_stands_on_the_value_not_the_label() {
    let (mut view, _tmp) = record_view(DIVIDER);
    let rows = screen(&mut view);
    assert!(rows[1].starts_with("name │ name"), "{rows:#?}");
    assert_eq!(
        at(&column_on(&mut view)),
        src(HEADER, 3),
        "the header's `name`: the divider draws no value of its own"
    );
    assert_eq!(lit(&view, H), vec![value_cell(0, 0)], "{rows:#?}");
}

#[test]
fn a_label_and_its_value_showing_the_same_header_cell_paint_only_the_value() {
    let (mut view, _tmp) = record_view(HEADER);
    column_on(&mut view);
    let label = (1, 2);
    assert!(
        !highlighted(&view, label),
        "the label `name` is not the cursor"
    );
    assert!(highlighted(&view, value_cell(0, 0)));
}

// ---- motions over the values ------------------------------------------

/// Feeds `keys` (one key) in the vi profile and returns what it
/// dispatched.
fn press(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn dispatched(fed: &Value) -> Vec<String> {
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

/// The keys pressed one after another and, after each, where the cursor
/// stands and which cells it is painted on.
fn walk(view: &mut EventLoop, keys: &[&str], height: u16) -> Vec<(String, Pos, Vec<Cell>)> {
    keys.iter()
        .map(|key| {
            press(view, key);
            ((*key).to_owned(), here(view), lit(view, height))
        })
        .collect()
}

/// A walk's expected steps: each key, the position and the one cell.
fn steps(expected: &[(&str, Pos, Cell)]) -> Vec<(String, Pos, Vec<Cell>)> {
    expected
        .iter()
        .map(|(key, pos, cell)| ((*key).to_owned(), *pos, vec![*cell]))
        .collect()
}

#[test]
fn l_at_a_values_end_steps_over_the_separator_and_label_onto_the_next_value_and_h_back() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    let keys = ["l", "l", "l", "l", "l", "h", "h"];
    assert_eq!(
        walk(&mut view, &keys, H),
        steps(&[
            ("l", src(ALICE, 4), value_cell(0, 1)),
            ("l", src(ALICE, 5), value_cell(0, 2)),
            ("l", src(ALICE, 6), value_cell(0, 3)),
            ("l", src(ALICE, 7), value_cell(0, 4)),
            ("l", src(ALICE, 11), value_cell(1, 0)),
            ("h", src(ALICE, 7), value_cell(0, 4)),
            ("h", src(ALICE, 6), value_cell(0, 3)),
        ]),
        "`e` of `Alice`, then `S` of `Stockholm`, and back"
    );
}

#[test]
fn view_goto_char_moves_as_the_keys_do() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    for _ in 0..5 {
        ok(
            &mut view,
            "view.goto",
            json!({"target": "char", "direction": "next"}),
        );
    }
    assert_eq!(here(&mut view), src(ALICE, 11), "`S` of `Stockholm`");
    assert_eq!(lit(&view, H), vec![value_cell(1, 0)]);
}

#[test]
fn word_motions_go_from_value_to_value() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    let keys = ["w", "w", "b", "b", "e", "e", "e"];
    assert_eq!(
        walk(&mut view, &keys, H),
        steps(&[
            ("w", src(ALICE, 11), value_cell(1, 0)),
            ("w", src(ALICE, 23), value_cell(2, 0)),
            ("b", src(ALICE, 11), value_cell(1, 0)),
            ("b", src(ALICE, 3), value_cell(0, 0)),
            ("e", src(ALICE, 7), value_cell(0, 4)),
            ("e", src(ALICE, 19), value_cell(1, 8)),
            ("e", src(ALICE, 24), value_cell(2, 1)),
        ]),
    );
}

#[test]
fn line_start_and_line_end_stay_in_the_value() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    let keys = ["$", "0", "w", "l", "l", "$", "0"];
    assert_eq!(
        walk(&mut view, &keys, H),
        steps(&[
            ("$", src(ALICE, 7), value_cell(0, 4)),
            ("0", src(ALICE, 3), value_cell(0, 0)),
            ("w", src(ALICE, 11), value_cell(1, 0)),
            ("l", src(ALICE, 12), value_cell(1, 1)),
            ("l", src(ALICE, 13), value_cell(1, 2)),
            ("$", src(ALICE, 19), value_cell(1, 8)),
            ("0", src(ALICE, 11), value_cell(1, 0)),
        ]),
        "`$` the value's last character, `0` its first, never the label"
    );
}

#[test]
fn j_and_k_move_over_the_records_lines_keeping_the_column() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    let keys = ["j", "j", "k", "k", "$", "j"];
    assert_eq!(
        walk(&mut view, &keys, H),
        steps(&[
            ("j", src(ALICE, 11), value_cell(1, 0)),
            ("j", src(ALICE, 23), value_cell(2, 0)),
            ("k", src(ALICE, 11), value_cell(1, 0)),
            ("k", src(ALICE, 3), value_cell(0, 0)),
            ("$", src(ALICE, 7), value_cell(0, 4)),
            ("j", src(ALICE, 15), value_cell(1, 4)),
        ]),
        "`name │ Alice`, `city │ Stockholm`, `age  │ 42`: the 5th cell of a value is the 5th"
    );
}

#[test]
fn with_the_column_cursor_on_j_moves_the_cursor_not_the_row() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    let fed = press(&mut view, "j");
    assert_eq!(dispatched(&fed), ["view.goto direction=next target=row"]);
    let text = shown(&mut view);
    assert!(text.contains("name │ Alice"), "the same row: {text}");
}

#[test]
fn in_the_headers_record_motions_stay_on_the_values() {
    let (mut view, _tmp) = record_view(HEADER);
    column_on(&mut view);
    let keys = ["$", "l", "j", "0", "b"];
    assert_eq!(
        walk(&mut view, &keys, H),
        steps(&[
            ("$", src(HEADER, 6), value_cell(0, 3)),
            ("l", src(HEADER, 10), value_cell(1, 0)),
            ("j", src(HEADER, 17), value_cell(2, 0)),
            ("0", src(HEADER, 17), value_cell(2, 0)),
            ("b", src(HEADER, 10), value_cell(1, 0)),
        ]),
        "`name`, `city`, `age` on the value side"
    );
}

// ---- no motion leaves the record --------------------------------------

#[test]
fn on_the_last_value_character_no_motion_moves() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    for key in ["j", "j", "$"] {
        press(&mut view, key);
    }
    assert_eq!(here(&mut view), src(ALICE, 24), "`2` of `42`");
    for keys in [&["l"][..], &["w"], &["e"], &["j"], &["$"], &["5", "j"]] {
        for key in keys {
            press(&mut view, key);
        }
        assert_eq!(here(&mut view), src(ALICE, 24), "after {keys:?}");
        assert_eq!(lit(&view, H), vec![value_cell(2, 1)], "after {keys:?}");
        assert!(
            shown(&mut view).contains("name │ Alice"),
            "the same record after {keys:?}"
        );
    }
}

#[test]
fn on_the_first_line_k_and_the_backward_motions_stay() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    for keys in [&["k"][..], &["h"], &["b"], &["0"], &["3", "k"]] {
        for key in keys {
            press(&mut view, key);
        }
        assert_eq!(here(&mut view), src(ALICE, 3), "after {keys:?}");
        assert_eq!(lit(&view, H), vec![value_cell(0, 0)], "after {keys:?}");
    }
}

#[test]
fn on_the_headers_last_value_character_motions_stay_in_the_headers_record() {
    let (mut view, _tmp) = record_view(HEADER);
    column_on(&mut view);
    for key in ["j", "j", "$", "j", "l", "w"] {
        press(&mut view, key);
    }
    assert_eq!(here(&mut view), src(HEADER, 19), "`e` of `age`");
    assert_eq!(lit(&view, H), vec![value_cell(2, 2)]);
}

#[test]
fn motions_stop_at_the_last_record_line_drawn_in_a_short_area() {
    // Two document rows: `name │ Alice` and `city │ Stockholm`.
    let height = 4;
    let (mut view, _tmp) = record_view_sized(ALICE, height);
    let rows = screen(&mut view);
    assert!(rows[2].starts_with("city │ Stockholm"), "{rows:#?}");
    // Not the breadcrumbs and the status line: they show the temporary
    // directory, whose random name may hold `42`.
    let drawn = rows[1..rows.len() - 1].join("\n");
    assert!(!drawn.contains("42"), "{rows:#?}");
    column_on(&mut view);
    let keys = ["j", "j", "$", "l", "w", "e", "5"];
    let mut got = walk(&mut view, &keys, height);
    got.pop();
    press(&mut view, "j");
    got.push(("5 j".to_owned(), here(&mut view), lit(&view, height)));
    assert_eq!(
        got,
        steps(&[
            ("j", src(ALICE, 11), value_cell(1, 0)),
            ("j", src(ALICE, 11), value_cell(1, 0)),
            ("$", src(ALICE, 19), value_cell(1, 8)),
            ("l", src(ALICE, 19), value_cell(1, 8)),
            ("w", src(ALICE, 19), value_cell(1, 8)),
            ("e", src(ALICE, 19), value_cell(1, 8)),
            ("5 j", src(ALICE, 19), value_cell(1, 8)),
        ]),
        "`Stockholm` is the last value drawn"
    );
}

// ---- another row shown, the record view off ---------------------------

fn record_step(view: &mut EventLoop, count: i64) -> Value {
    ok(view, "view.record_step", json!({"count": count}))
}

#[test]
fn a_row_step_while_the_cursor_is_on_puts_it_on_the_new_records_first_value() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    for key in ["w", "l", "l"] {
        press(&mut view, key);
    }
    record_step(&mut view, 1);
    assert!(shown(&mut view).contains("name │ Bob"));
    assert_eq!(here(&mut view), src(BOB, 3), "`B` of `Bob`");
    assert_eq!(lit(&view, H), vec![value_cell(0, 0)]);
    press(&mut view, "j");
    assert_eq!(
        here(&mut view),
        src(BOB, 9),
        "the cursor moves in Bob's record"
    );
    record_step(&mut view, -1);
    assert!(shown(&mut view).contains("name │ Alice"));
    assert_eq!(here(&mut view), src(ALICE, 3), "`A` of `Alice`");
    assert_eq!(lit(&view, H), vec![value_cell(0, 0)]);
}

#[test]
fn a_row_step_from_the_headers_record_puts_the_cursor_on_the_first_rows_first_value() {
    let (mut view, _tmp) = record_view(HEADER);
    column_on(&mut view);
    press(&mut view, "$");
    record_step(&mut view, 1);
    assert!(shown(&mut view).contains("name │ Alice"));
    assert_eq!(here(&mut view), src(ALICE, 3));
    assert_eq!(lit(&view, H), vec![value_cell(0, 0)]);
}

/// Every cell of the document rows that shows source offset `offset`.
fn showing(view: &mut EventLoop, offset: usize) -> Vec<Cell> {
    let mut cells = Vec::new();
    for y in 2..H {
        for x in 1..=W {
            if source_offset(view.view_mut(), x, y) == Some(offset) {
                cells.push((x, y));
            }
        }
    }
    cells
}

/// Moves the cursor with `keys` in Alice's record onto `o` of
/// `Stockholm`, turns the record view off, and checks that the cursor
/// still stands on that character, painted on the table's cell that
/// shows it.
fn record_off_keeps_the_character(keys: &[&str]) {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    for key in keys {
        press(&mut view, key);
    }
    let stoc = src(ALICE, 13);
    assert_eq!(here(&mut view), stoc, "`o` of `Stockholm` after {keys:?}");
    ok(&mut view, "view.record", json!({"enabled": false}));
    let rows = screen(&mut view);
    assert!(
        rows.iter()
            .any(|r| r.contains("Alice") && r.contains("Stockholm")),
        "the document's table: {rows:#?}"
    );
    assert_eq!(here(&mut view), stoc);
    let cells = showing(&mut view, stoc.2);
    assert_eq!(cells.len(), 1, "{rows:#?}");
    assert_eq!(
        lit(&view, H),
        cells,
        "painted on the table's cell: {rows:#?}"
    );
}

#[test]
fn the_record_view_turned_off_keeps_the_cursor_on_its_character() {
    // `j` moves to the record's second line, `city │ Stockholm`.
    record_off_keeps_the_character(&["j", "l", "l"]);
}

#[test]
fn the_record_view_turned_off_keeps_the_character_reached_along_the_source_line() {
    record_off_keeps_the_character(&["w", "l", "l"]);
}

#[test]
fn with_the_record_view_off_the_column_cursor_on_a_table_row_behaves_as_before() {
    let (mut view, _tmp) = selecting(FIXTURE, "doc.md", W, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": ALICE}));
    let got = column_on(&mut view);
    assert_eq!(at(&got), src(ALICE, 3), "`A` of `Alice`");
    assert_eq!(lit(&view, H), showing(&mut view, offset_of(ALICE, 3)));
    press(&mut view, "j");
    assert_eq!(here(&mut view).0, BOB, "the row below in the document");
    press(&mut view, "j");
    assert!(
        here(&mut view).0 > BOB,
        "out of the table: {:?}",
        here(&mut view)
    );
}

// ---- a record with no value character ---------------------------------

/// The fixture with a body row whose values are all empty between Alice
/// and Bob: source line 6 `|  |  |  |`, Bob on line 7.
const WITH_EMPTY: &str = "intro\n\n| name | city | age |\n|---|---|---|\n| Alice | Stockholm | 42 |\n|  |  |  |\n| Bob | Oslo | 7 |\n\ntail\n";
const EMPTY: usize = 6;

/// A viewer on [`WITH_EMPTY`] in the vi profile, its cursor on source
/// line `line`, the record view on.
fn with_empty(line: usize) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(WITH_EMPTY, "doc.md", W, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": line}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    (view, tmp)
}

/// The column cursor is off: `view.cursor` reports no `col`, and no
/// selection stands.
fn column_off(view: &mut EventLoop) {
    let cursor = ok(view, "view.cursor", json!({}));
    assert!(
        cursor.get("col").is_none(),
        "the column cursor is on: {cursor}"
    );
    let error = dispatch(view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "a selection stands: {error}");
}

fn shows_the_empty_record(view: &mut EventLoop) {
    let rows = screen(view);
    assert!(
        rows[1].starts_with("name │") && rows[1].trim_end().ends_with('│'),
        "the empty row's record: {rows:#?}"
    );
}

#[test]
fn in_a_record_with_no_value_character_view_column_fails_and_paints_nothing() {
    let (mut view, _tmp) = with_empty(EMPTY);
    shows_the_empty_record(&mut view);
    let error = dispatch(&mut view, "view.column", json!({"enabled": true})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    column_off(&mut view);
    assert_eq!(lit(&view, H), [], "nothing painted");
    let error = dispatch(&mut view, "view.column", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "flipping it on fails as well: {error}");
    column_off(&mut view);
}

#[test]
fn in_a_record_with_no_value_character_sel_start_fails_and_selects_nothing() {
    for mode in ["char", "line"] {
        let (mut view, _tmp) = with_empty(EMPTY);
        let error = dispatch(&mut view, "sel.start", json!({"mode": mode})).unwrap_err();
        assert_eq!(error["code"], 1002, "{mode}: {error}");
        column_off(&mut view);
        assert_eq!(lit(&view, H), [], "{mode}: nothing painted");
    }
}

#[test]
fn in_a_record_with_no_value_character_v_gives_the_error_and_selects_nothing() {
    let (mut view, _tmp) = with_empty(EMPTY);
    let fed = press(&mut view, "v");
    let dispatched = fed["dispatched"].as_array().unwrap();
    assert_eq!(dispatched.len(), 1, "{fed}");
    assert_eq!(dispatched[0]["error"]["code"], 1002, "{fed}");
    column_off(&mut view);
    assert_eq!(lit(&view, H), [], "nothing painted");
}

#[test]
fn a_row_step_onto_a_record_with_no_value_character_turns_the_cursor_off() {
    let (mut view, _tmp) = with_empty(ALICE);
    column_on(&mut view);
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    press(&mut view, "w");
    record_step(&mut view, 1);
    shows_the_empty_record(&mut view);
    column_off(&mut view);
    assert_eq!(lit(&view, H), [], "nothing painted");
    record_step(&mut view, 1);
    assert!(shown(&mut view).contains("name │ Bob"));
    column_off(&mut view);

    let (mut view, _tmp) = with_empty(EMPTY + 1);
    column_on(&mut view);
    press(&mut view, "v");
    record_step(&mut view, -1);
    shows_the_empty_record(&mut view);
    column_off(&mut view);
    assert_eq!(lit(&view, H), []);
}

#[test]
fn a_scroll_onto_a_record_with_no_value_character_turns_the_cursor_off() {
    let rows: String = (1..=30)
        .map(|n| {
            if n == 1 {
                "| r1 | v1 |\n".to_owned()
            } else {
                "|  |  |\n".to_owned()
            }
        })
        .collect();
    let text = format!("| h | g |\n|---|---|\n{rows}");
    let (mut view, _tmp) = selecting(&text, "doc.md", W, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": 3}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    assert!(shown(&mut view).contains("h │ r1"));
    column_on(&mut view);
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    ok(&mut view, "view.scroll", json!({"unit": "half_page"}));
    assert!(!shown(&mut view).contains("h │ r1"), "another row shown");
    column_off(&mut view);
    assert_eq!(lit(&view, H), []);
}
