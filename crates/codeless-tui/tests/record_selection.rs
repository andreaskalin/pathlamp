//! Selecting in the record view (`view.record`, `sel.start`, `sel.get`,
//! `sel.yank`, a mouse drag): a selection covers the record's values
//! only, never a label, the separator or padding; it is painted on the
//! value cells shown selected, and its text is the selected part of each
//! value, in the order shown, one value per line, no line end after the
//! last. Turning the record view on or off, or another row shown, clears
//! it.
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
//! 6 `| Bob | Oslo | 7 |`, 7 blank, 8 `tail`.

mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use mouse_select_common::*;
use serde_json::{Value, json};

const FIXTURE: &str = "intro\n\n| name | city | age |\n|---|---|---|\n| Alice | Stockholm | 42 |\n| Bob | Oslo | 7 |\n\ntail\n";
const W: u16 = 40;
const H: u16 = 12;

const ALICE: usize = 5;

/// The byte offset of the `col`th character (from 1) of source line
/// `line` of `text`.
fn offset_in(text: &str, line: usize, col: usize) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    start
        + text[start..]
            .char_indices()
            .nth(col - 1)
            .map(|(i, _)| i)
            .unwrap()
}

fn offset_of(line: usize, col: usize) -> usize {
    offset_in(FIXTURE, line, col)
}

/// The cell of the `index`th character (from 0) of the value on record
/// line `field` (from 0: `name`, `city`, `age`).
fn value_cell(field: u16, index: u16) -> Cell {
    (8 + index, 2 + field)
}

/// The cells of the characters `from..=to` of the value on record line
/// `field`.
fn value_cells(field: u16, from: u16, to: u16) -> Vec<Cell> {
    (from..=to).map(|index| value_cell(field, index)).collect()
}

/// A viewer on `text`, `width` columns wide, in the vi profile, its
/// cursor on source line `line`, the record view on.
fn record_of(text: &str, width: u16, line: usize) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(text, "doc.md", width, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": line}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    (view, tmp)
}

fn record_view(line: usize) -> (EventLoop, tempfile::TempDir) {
    record_of(FIXTURE, W, line)
}

fn column_on(view: &mut EventLoop) {
    ok(view, "view.column", json!({"enabled": true}));
}

fn start(view: &mut EventLoop, mode: &str) {
    ok(view, "sel.start", json!({"mode": mode}));
}

fn yank(view: &mut EventLoop) {
    ok(view, "sel.yank", json!({"target": "selection"}));
}

fn goto(view: &mut EventLoop, target: &str, direction: &str) {
    ok(
        view,
        "view.goto",
        json!({"target": target, "direction": direction}),
    );
}

/// Feeds `keys` (one key) in the vi profile and returns what it
/// dispatched.
fn press(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn presses(view: &mut EventLoop, keys: &[&str]) {
    for key in keys {
        press(view, key);
    }
}

fn dispatched(fed: &Value) -> Vec<String> {
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

/// The cells of the document rows painted reversed: the selection's,
/// and the column cursor's, which stands inside it.
fn painted(view: &EventLoop) -> Vec<Cell> {
    highlight(view, W, H)
}

// ---- a character selection inside one value ---------------------------

#[test]
fn a_char_selection_inside_one_value_is_painted_returned_and_yanked_as_shown() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    goto(&mut view, "row", "next");
    start(&mut view, "char");
    for _ in 0..3 {
        goto(&mut view, "char", "next");
    }
    let rows = screen(&mut view);
    assert!(rows[2].starts_with("city │ Stockholm"), "{rows:#?}");
    assert_eq!(
        painted(&view),
        value_cells(1, 0, 3),
        "`Stoc` painted in the record: {rows:#?}"
    );
    assert_eq!(
        sel_range(&mut view),
        Some((offset_of(ALICE, 11), offset_of(ALICE, 15)))
    );
    assert_eq!(selected(&mut view).as_deref(), Some("Stoc"));
    yank(&mut view);
    assert_eq!(copied(), ["Stoc"]);
}

#[test]
fn a_char_selection_made_against_the_reading_direction_is_the_same() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    goto(&mut view, "row", "next");
    for _ in 0..3 {
        goto(&mut view, "char", "next");
    }
    start(&mut view, "char");
    for _ in 0..3 {
        goto(&mut view, "char", "prev");
    }
    assert_eq!(painted(&view), value_cells(1, 0, 3));
    assert_eq!(
        sel_range(&mut view),
        Some((offset_of(ALICE, 11), offset_of(ALICE, 15)))
    );
    assert_eq!(selected(&mut view).as_deref(), Some("Stoc"));
    yank(&mut view);
    assert_eq!(copied(), ["Stoc"]);
}

// ---- the keys ----------------------------------------------------------

#[test]
fn x_v_j_v_l_l_y_in_vi_copies_what_the_record_shows_selected() {
    let (mut view, _tmp) = selecting(FIXTURE, "doc.md", W, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": ALICE}));
    assert_eq!(dispatched(&press(&mut view, "x")), ["view.record"]);
    assert_eq!(
        dispatched(&press(&mut view, "v")),
        ["view.column enabled=true"]
    );
    assert_eq!(
        dispatched(&press(&mut view, "j")),
        ["view.goto direction=next target=row"],
        "the cursor's line step, not a scroll"
    );
    assert_eq!(dispatched(&press(&mut view, "v")), ["sel.start mode=char"]);
    presses(&mut view, &["l", "l"]);
    assert_eq!(painted(&view), value_cells(1, 0, 2), "`Sto` shown selected");
    assert_eq!(
        dispatched(&press(&mut view, "y")),
        ["sel.yank target=selection"]
    );
    assert_eq!(copied(), ["Sto"], "never text of the row as laid out");
}

#[test]
fn v_v_and_word_motions_over_the_values_copy_the_values_not_the_raw_row() {
    let (mut view, _tmp) = selecting(FIXTURE, "doc.md", W, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": ALICE}));
    presses(&mut view, &["x", "v", "v", "w", "w"]);
    let mut wanted = value_cells(0, 0, 4);
    wanted.extend(value_cells(1, 0, 8));
    wanted.push(value_cell(2, 0));
    assert_eq!(painted(&view), wanted);
    press(&mut view, "y");
    assert_eq!(
        copied(),
        ["Alice\nStockholm\n4"],
        "not `Alice | Stockholm | 4`"
    );
}
