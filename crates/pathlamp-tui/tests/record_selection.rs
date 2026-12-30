//! Selecting in the record view (`view.record`, `sel.start`, `sel.get`,
//! `sel.yank`, a mouse drag): a selection covers the record's values
//! only, never a label, the separator or padding; it is painted on the
//! value cells shown selected, and its text is the selected part of each
//! value, in the order shown, one value per line, no line end after the
//! last; `y` of one by lines copies the record's source line. Turning the record view on or off, or another row shown, clears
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

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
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

// ---- across fields ------------------------------------------------------

#[test]
fn a_selection_across_two_values_is_their_parts_one_per_line_and_no_label() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    presses(&mut view, &["l", "l"]);
    start(&mut view, "char");
    // `j` keeps the column: `o` of `Stockholm`; then onto its `k`.
    presses(&mut view, &["j", "l", "l"]);
    let mut wanted = value_cells(0, 2, 4);
    wanted.extend(value_cells(1, 0, 4));
    assert_eq!(painted(&view), wanted, "{:#?}", screen(&mut view));
    assert_eq!(
        sel_range(&mut view),
        Some((offset_of(ALICE, 5), offset_of(ALICE, 16)))
    );
    assert_eq!(selected(&mut view).as_deref(), Some("ice\nStock"));
    yank(&mut view);
    assert_eq!(copied(), ["ice\nStock"]);
}

#[test]
fn a_selection_across_three_values_has_the_middle_one_whole() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    presses(&mut view, &["l", "l", "l"]);
    start(&mut view, "char");
    presses(&mut view, &["w", "w"]);
    let mut wanted = value_cells(0, 3, 4);
    wanted.extend(value_cells(1, 0, 8));
    wanted.push(value_cell(2, 0));
    assert_eq!(painted(&view), wanted);
    assert_eq!(
        sel_range(&mut view),
        Some((offset_of(ALICE, 6), offset_of(ALICE, 24)))
    );
    assert_eq!(selected(&mut view).as_deref(), Some("ce\nStockholm\n4"));
    yank(&mut view);
    assert_eq!(copied(), ["ce\nStockholm\n4"]);
}

/// The cells painted reversed in a viewer `width` columns wide.
fn painted_in(view: &EventLoop, width: u16) -> Vec<Cell> {
    highlight(view, width, H)
}

const EMPTY_CITY: &str = "intro\n\n| name | city | age |\n|---|---|---|\n| Eve |  | 30 |\n";

#[test]
fn an_empty_value_between_two_selected_ones_is_an_empty_line() {
    let (mut view, _tmp) = record_of(EMPTY_CITY, W, 5);
    let rows = screen(&mut view);
    assert_eq!(rows[2].trim_end(), "city │", "{rows:#?}");
    // From `v` of `Eve` to `3` of `30`.
    set(
        &mut view,
        offset_in(EMPTY_CITY, 5, 4),
        offset_in(EMPTY_CITY, 5, 13),
    );
    let mut wanted = value_cells(0, 1, 2);
    wanted.push(value_cell(2, 0));
    assert_eq!(painted(&view), wanted, "{rows:#?}");
    assert_eq!(selected(&mut view).as_deref(), Some("ve\n\n3"));
    yank(&mut view);
    assert_eq!(copied(), ["ve\n\n3"]);
}

/// At 20 columns the value `one two three four five six` wraps after
/// `three`: `k │ a`, `v │ one two three`, `  │ four five six`; every value
/// starts at the 5th cell.
const WRAPPED: &str =
    "intro\n\n| k | v |\n|---|---|\n| a | one two three four five six |\n| b | x |\n";
const NARROW: u16 = 20;

fn wrapped_record() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = record_of(WRAPPED, NARROW, 5);
    let rows = screen(&mut view);
    assert_eq!(rows[1].trim_end(), "k │ a", "{rows:#?}");
    assert_eq!(rows[2].trim_end(), "v │ one two three", "{rows:#?}");
    assert_eq!(rows[3].trim_end(), "  │ four five six", "{rows:#?}");
    (view, tmp)
}

/// The cells `from..=to` of row `row`.
fn run(row: u16, from: u16, to: u16) -> Vec<Cell> {
    (from..=to).map(|x| (x, row)).collect()
}

#[test]
fn a_wrapped_value_is_one_piece_with_the_space_it_was_wrapped_at() {
    let (mut view, _tmp) = wrapped_record();
    column_on(&mut view);
    start(&mut view, "char");
    // `a`, then `o` of `one`, `f` of `four`, `f` of `five`.
    presses(&mut view, &["j", "j", "w"]);
    // The blank cell the value wrapped at (after `three`) may be drawn
    // selected or not; every other cell is pinned.
    let got: Vec<Cell> = painted_in(&view, NARROW)
        .into_iter()
        .filter(|&cell| cell != (18, 3))
        .collect();
    let mut wanted = vec![(5, 2)];
    wanted.extend(run(3, 5, 17));
    wanted.extend(run(4, 5, 10));
    assert_eq!(got, wanted, "{:#?}", screen(&mut view));
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("a\none two three four f")
    );
    yank(&mut view);
    assert_eq!(copied(), ["a\none two three four f"]);
}

/// The header's source line.
const HEADER: usize = 3;

#[test]
fn sel_set_from_the_header_into_the_row_paints_and_yields_values_only() {
    let (mut view, _tmp) = record_view(ALICE);
    // From the header's `name` to `o` of `Stockholm`: the labels show
    // the header's source, but are never selected.
    set(&mut view, offset_of(HEADER, 3), offset_of(ALICE, 14));
    let mut wanted = value_cells(0, 0, 4);
    wanted.extend(value_cells(1, 0, 2));
    assert_eq!(painted(&view), wanted, "{:#?}", screen(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("Alice\nSto"));
    yank(&mut view);
    assert_eq!(copied(), ["Alice\nSto"]);
}

// ---- line mode ----------------------------------------------------------

#[test]
fn shift_v_j_selects_the_first_two_record_lines_values() {
    let (mut view, _tmp) = selecting(FIXTURE, "doc.md", W, H);
    ok(&mut view, "keys.profile", json!({"name": "vi"}));
    ok(&mut view, "view.cursor", json!({"line": ALICE}));
    press(&mut view, "x");
    assert_eq!(dispatched(&press(&mut view, "V")), ["sel.start mode=line"]);
    let mut wanted = value_cells(0, 0, 4);
    assert_eq!(painted(&view), wanted, "the first record line's value");
    assert_eq!(selected(&mut view).as_deref(), Some("Alice"));
    press(&mut view, "j");
    wanted.extend(value_cells(1, 0, 8));
    assert_eq!(painted(&view), wanted);
    assert_eq!(selected(&mut view).as_deref(), Some("Alice\nStockholm"));
    press(&mut view, "y");
    // By lines the record's source line is copied, not the values alone.
    assert_eq!(copied(), ["| Alice | Stockholm | 42 |\n"]);
}

#[test]
fn a_line_selection_on_a_wrapped_values_second_line_is_that_line_only() {
    let (mut view, _tmp) = wrapped_record();
    column_on(&mut view);
    presses(&mut view, &["j", "j"]);
    start(&mut view, "line");
    assert_eq!(painted_in(&view, NARROW), run(4, 5, 17));
    assert_eq!(selected(&mut view).as_deref(), Some("four five six"));
    yank(&mut view);
    let line = WRAPPED.lines().find(|line| line.contains("four five six"));
    assert_eq!(copied(), [format!("{}\n", line.unwrap())]);
}

// ---- the mouse ----------------------------------------------------------

#[test]
fn a_drag_from_one_value_to_another_selects_and_paints_the_values_between() {
    let (mut view, _tmp) = record_view(ALICE);
    drag(&mut view, value_cell(0, 2), value_cell(1, 4));
    let mut wanted = value_cells(0, 2, 4);
    wanted.extend(value_cells(1, 0, 4));
    assert_eq!(painted(&view), wanted, "{:#?}", screen(&mut view));
    assert_eq!(
        sel_range(&mut view),
        Some((offset_of(ALICE, 5), offset_of(ALICE, 16)))
    );
    assert_eq!(selected(&mut view).as_deref(), Some("ice\nStock"));
}

#[test]
fn a_drag_from_a_label_or_the_separator_starts_at_the_nearest_value_character() {
    // `city │ Stockholm`: the label's cells 1 to 4, padding 5, the
    // separator 6, padding 7.
    for from in [(1, 3), (4, 3), (5, 3), (6, 3), (7, 3)] {
        let (mut view, _tmp) = record_view(ALICE);
        drag(&mut view, from, value_cell(1, 4));
        assert_eq!(painted(&view), value_cells(1, 0, 4), "from {from:?}");
        assert_eq!(selected(&mut view).as_deref(), Some("Stock"), "{from:?}");
    }
}

#[test]
fn a_drag_in_the_headers_record_paints_the_values_and_not_the_labels() {
    let (mut view, _tmp) = record_view(HEADER);
    drag(&mut view, value_cell(0, 1), value_cell(1, 1));
    let mut wanted = value_cells(0, 1, 3);
    wanted.extend(value_cells(1, 0, 1));
    assert_eq!(painted(&view), wanted, "{:#?}", screen(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("ame\nci"));
}

// ---- the record's end ---------------------------------------------------

fn sorted(mut cells: Vec<Cell>) -> Vec<Cell> {
    cells.sort_by_key(|&(x, y)| (y, x));
    cells
}

fn shown(view: &mut EventLoop) -> String {
    screen(view).join("\n")
}

#[test]
fn a_drag_onto_the_status_line_or_below_the_last_field_ends_at_the_last_value_character() {
    for to in [(5, 12), (5, 6), (40, 4), (1, 5)] {
        let (mut view, _tmp) = record_view(ALICE);
        drag(&mut view, value_cell(1, 0), to);
        let mut wanted = value_cells(1, 0, 8);
        wanted.extend(value_cells(2, 0, 1));
        assert_eq!(sorted(painted(&view)), wanted, "to {to:?}");
        assert_eq!(
            selected(&mut view).as_deref(),
            Some("Stockholm\n42"),
            "to {to:?}"
        );
    }
}

#[test]
fn motions_past_the_last_field_stop_at_the_records_end() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    press(&mut view, "j");
    start(&mut view, "char");
    // `j j` reaches the age line at the cursor's column and stays there
    // (record-cursor); `$` then takes the selection to the record's end.
    for keys in [
        &["j", "j", "$"][..],
        &["$"],
        &["l"],
        &["w"],
        &["e"],
        &["5", "j"],
    ] {
        presses(&mut view, keys);
        assert_eq!(
            selected(&mut view).as_deref(),
            Some("Stockholm\n42"),
            "after {keys:?}"
        );
        assert!(shown(&mut view).contains("name │ Alice"), "{keys:?}");
    }
    let mut wanted = value_cells(1, 0, 8);
    wanted.extend(value_cells(2, 0, 1));
    assert_eq!(painted(&view), wanted);
}

// ---- clearing -----------------------------------------------------------

fn no_selection(view: &mut EventLoop) {
    let error = dispatch(view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
}

#[test]
fn turning_the_record_view_off_clears_a_selection_made_in_it() {
    let (mut view, _tmp) = record_view(ALICE);
    drag(&mut view, value_cell(0, 2), value_cell(1, 4));
    assert!(selected(&mut view).is_some(), "the drag selected");
    ok(&mut view, "view.record", json!({"enabled": false}));
    no_selection(&mut view);
    assert_eq!(painted(&view), [], "the table with no selection left");

    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    start(&mut view, "char");
    press(&mut view, "w");
    assert!(selected(&mut view).is_some());
    ok(&mut view, "view.record", json!({"enabled": false}));
    no_selection(&mut view);
}

#[test]
fn turning_the_record_view_on_clears_a_selection_made_in_the_table() {
    let (mut view, _tmp) = selecting(FIXTURE, "doc.md", W, H);
    ok(&mut view, "view.cursor", json!({"line": ALICE}));
    set(&mut view, offset_of(ALICE, 11), offset_of(ALICE, 16));
    assert_eq!(selected(&mut view).as_deref(), Some("Stock"));
    ok(&mut view, "view.record", json!({"enabled": true}));
    no_selection(&mut view);
    assert_eq!(painted(&view), []);
}

#[test]
fn a_row_step_clears_the_selection() {
    let (mut view, _tmp) = record_view(ALICE);
    drag(&mut view, value_cell(0, 2), value_cell(1, 4));
    assert!(selected(&mut view).is_some(), "the drag selected");
    ok(&mut view, "view.record_step", json!({"count": 1}));
    assert!(shown(&mut view).contains("name │ Bob"));
    no_selection(&mut view);
    assert_eq!(painted(&view), []);

    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    start(&mut view, "char");
    press(&mut view, "w");
    ok(&mut view, "view.record_step", json!({"count": 1}));
    assert!(shown(&mut view).contains("name │ Bob"));
    no_selection(&mut view);
    assert_eq!(
        painted(&view),
        [value_cell(0, 0)],
        "the column cursor on `B` and no selection"
    );
}

#[test]
fn a_half_page_scroll_that_shows_another_row_clears_the_selection() {
    let rows: String = (1..=30).map(|n| format!("| r{n} | v{n} |\n")).collect();
    let text = format!("| h | g |\n|---|---|\n{rows}");
    let (mut view, _tmp) = record_of(&text, W, 3);
    assert!(shown(&mut view).contains("h │ r1"));
    drag(&mut view, (5, 2), (6, 3));
    assert_eq!(selected(&mut view).as_deref(), Some("r1\nv1"));
    ok(&mut view, "view.scroll", json!({"unit": "half_page"}));
    assert!(!shown(&mut view).contains("h │ r1"), "another row shown");
    no_selection(&mut view);
    assert_eq!(painted(&view), []);
}

#[test]
fn j_after_a_drag_steps_a_row_and_clears_the_selection() {
    let (mut view, _tmp) = record_view(ALICE);
    drag(&mut view, value_cell(0, 2), value_cell(1, 4));
    assert!(selected(&mut view).is_some(), "the drag selected");
    assert_eq!(dispatched(&press(&mut view, "j")), ["view.record_step"]);
    assert!(shown(&mut view).contains("name │ Bob"));
    no_selection(&mut view);
    assert_eq!(painted(&view), []);
}

#[test]
fn j_after_sel_set_steps_a_row_and_clears_the_selection() {
    let (mut view, _tmp) = record_view(ALICE);
    set(&mut view, offset_of(ALICE, 11), offset_of(ALICE, 16));
    assert_eq!(
        dispatched(&press(&mut view, "j")),
        ["view.record_step"],
        "`record` under `select`, not `document`'s scroll"
    );
    assert!(shown(&mut view).contains("name │ Bob"));
    no_selection(&mut view);
    assert_eq!(painted(&view), []);
}

#[test]
fn a_motion_within_the_row_keeps_the_selection() {
    let (mut view, _tmp) = record_view(ALICE);
    column_on(&mut view);
    start(&mut view, "char");
    presses(&mut view, &["l", "j", "k"]);
    assert!(shown(&mut view).contains("name │ Alice"));
    assert_eq!(selected(&mut view).as_deref(), Some("Al"));
    assert_eq!(painted(&view), value_cells(0, 0, 1));
}
