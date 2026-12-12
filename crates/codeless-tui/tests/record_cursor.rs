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

use codeless_tui::EventLoop;
use mouse_select_common::*;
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
