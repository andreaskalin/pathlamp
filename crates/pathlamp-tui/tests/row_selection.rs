//! Selecting by rows (P48): `sel.start mode=line` selects whole rows as
//! drawn, from the row the anchor is on to the row the cursor is on,
//! `sel.start` turns the column cursor on, and while rows are added the
//! text stays where it is. What `sel.get` returns is the source those
//! rows show: a row that is all of its source line is that line with
//! its markup and its line end; a row of a wrapped or joined paragraph
//! is what it shows, and has the line end only when it ends the line.
//!
//! Cells are 1-based `(column, row)`; document rows are 2 to height - 1.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::mouse::source_offset;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;

/// Three source lines drawn joined, as three rows at 20 columns; an
/// empty line; a last line.
const PARA: &str = "aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh iiii\n\nlast\n";
const W: u16 = 20;
const H: u16 = 12;

fn para() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(PARA, "para.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "aaaa bbbb cccc dddd");
    assert_eq!(rows[2], "eeee ffff gggg hhhh");
    assert_eq!(rows[3], "iiii");
    assert_eq!(rows[4], "");
    assert_eq!(rows[5], "last");
    (view, tmp)
}

fn at(needle: &str) -> usize {
    PARA.find(needle).unwrap()
}

fn start(view: &mut EventLoop, mode: &str) {
    ok(view, "sel.start", json!({ "mode": mode }));
}

fn row(view: &mut EventLoop, dir: &str) {
    go(view, "row", dir, 1);
}

/// The cells `from..=to` of screen row `y`.
fn cells(from: u16, to: u16, y: u16) -> Vec<(u16, u16)> {
    (from..=to).map(|x| (x, y)).collect()
}

/// The layout line the cursor is on, from 0.
fn index(view: &mut EventLoop) -> u64 {
    num(&report(view), "index") as u64
}

fn lit(view: &EventLoop) -> Vec<(u16, u16)> {
    highlight(view, W, H)
}

/// The selection is the source `range`, and its text what `doc.text`
/// returns for it.
fn assert_selected(view: &mut EventLoop, range: (usize, usize), text: &str) {
    assert_eq!(sel_range(view), Some(range));
    assert_eq!(selected(view).as_deref(), Some(text));
    assert_eq!(doc_text(view, range.0, range.1), text);
}

// ---- what a row is -------------------------------------------------------

#[test]
fn a_row_in_the_middle_of_a_joined_paragraph_is_what_it_shows_and_no_line_end() {
    let (mut view, _tmp) = para();
    place(&mut view, 2, 11);
    assert_eq!(index(&mut view), 1, "the first f, row 2");
    start(&mut view, "line");
    assert_selected(
        &mut view,
        (at("eeee"), at("hhhh") + 4),
        "eeee ffff gggg\nhhhh",
    );
    assert_eq!(lit(&view), cells(1, 19, 3), "the whole row and no other");
}

#[test]
fn the_first_row_of_a_paragraph_starts_its_source_line_and_ends_where_the_row_does() {
    let (mut view, _tmp) = para();
    place(&mut view, 1, 6);
    start(&mut view, "line");
    assert_selected(&mut view, (0, at("dddd") + 4), "aaaa bbbb cccc\ndddd");
    assert_eq!(lit(&view), cells(1, 19, 2));
}

#[test]
fn the_last_row_of_a_paragraph_has_the_line_end_of_the_source_line_it_ends() {
    let (mut view, _tmp) = para();
    place(&mut view, 3, 7);
    assert_eq!(index(&mut view), 2);
    start(&mut view, "line");
    assert_selected(&mut view, (at("iiii"), at("iiii") + 5), "iiii\n");
    assert_eq!(lit(&view), cells(1, 4, 4));
}

#[test]
fn an_empty_line_selected_by_rows_is_its_line_end() {
    let (mut view, _tmp) = para();
    place(&mut view, 4, 1);
    start(&mut view, "line");
    assert_selected(&mut view, (at("\n\nlast") + 1, at("last")), "\n");
    assert_eq!(lit(&view), vec![(1, 5)], "only the cursor's cell");
}

#[test]
fn a_row_that_is_all_of_its_source_line_is_the_line_with_its_markup_and_its_end() {
    let doc =
        "# Head\n\n- item one\n\n```\n  ab\n```\n\n| a | b |\n|---|---|\n| c | d |\n\n> quote\n";
    let lines = [
        (1, "# Head\n"),
        (3, "- item one\n"),
        (6, "  ab\n"),
        (9, "| a | b |\n"),
        (11, "| c | d |\n"),
        (13, "> quote\n"),
    ];
    for (line, text) in lines {
        let (mut view, _tmp) = selecting(doc, "blocks.md", 40, 24);
        ok(&mut view, "view.cursor", json!({ "line": line }));
        start(&mut view, "line");
        let from = line_start(doc, line);
        assert_selected(&mut view, (from, from + text.len()), text);
    }
}

#[test]
fn the_last_row_of_a_text_without_a_final_line_end_has_none() {
    let (mut view, _tmp) = selecting("one\n\ntwo", "t.txt", W, H);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    start(&mut view, "line");
    assert_eq!(selected(&mut view).as_deref(), Some("two"));
}

// ---- rows added and taken back --------------------------------------------

#[test]
fn each_row_down_adds_exactly_one_row_and_each_row_up_takes_one_back() {
    let (mut view, _tmp) = para();
    place(&mut view, 1, 6);
    start(&mut view, "line");
    let grown = [
        ("aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh", 2),
        ("aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh iiii\n", 3),
        ("aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh iiii\n\n", 4),
        (
            "aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh iiii\n\nlast\n",
            5,
        ),
    ];
    for (text, _) in grown {
        row(&mut view, "next");
        assert_eq!(selected(&mut view).as_deref(), Some(text));
    }
    let mut all = cells(1, 19, 2);
    all.extend(cells(1, 19, 3));
    all.extend(cells(1, 4, 4));
    all.extend(cells(1, 1, 5));
    all.extend(cells(1, 4, 6));
    assert_eq!(lit(&view), all, "whole rows; the empty line has one cell");
    for (text, _) in grown.iter().rev().skip(1) {
        row(&mut view, "prev");
        assert_eq!(selected(&mut view).as_deref(), Some(*text));
    }
    row(&mut view, "prev");
    assert_selected(&mut view, (0, at("dddd") + 4), "aaaa bbbb cccc\ndddd");
    assert_eq!(top(&mut view), 0);
}

#[test]
fn rows_selected_upwards_run_from_the_cursor_s_row_to_the_anchor_s() {
    let (mut view, _tmp) = para();
    place(&mut view, 3, 7);
    start(&mut view, "line");
    row(&mut view, "prev");
    assert_selected(
        &mut view,
        (at("eeee"), at("iiii") + 5),
        "eeee ffff gggg\nhhhh iiii\n",
    );
    row(&mut view, "prev");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some(&PARA[..at("\n\nlast") + 1])
    );
    // Past the anchor the other way.
    go(&mut view, "row", "next", 4);
    assert_eq!(selected(&mut view).as_deref(), Some("iiii\n\nlast\n"));
}

#[test]
fn a_sideways_motion_onto_the_next_row_adds_that_row_and_none_on_the_row_adds_nothing() {
    let (mut view, _tmp) = para();
    place(&mut view, 1, 6);
    start(&mut view, "line");
    next(&mut view, "word");
    edge(&mut view, "line_end");
    assert_eq!(selected(&mut view).as_deref(), Some("aaaa bbbb cccc\ndddd"));
    next(&mut view, "char");
    assert_eq!(here(&mut view), (2, 6), "the first e");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh")
    );
}

#[test]
fn the_other_mode_keeps_the_ends_and_changes_what_they_cover() {
    let (mut view, _tmp) = para();
    place(&mut view, 1, 6);
    start(&mut view, "char");
    row(&mut view, "next");
    assert_eq!(here(&mut view), (2, 11));
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("bbbb cccc\ndddd eeee f")
    );
    start(&mut view, "line");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh")
    );
    start(&mut view, "char");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("bbbb cccc\ndddd eeee f")
    );
}

#[test]
fn sel_extend_in_line_mode_takes_the_row_of_the_position_given() {
    let (mut view, _tmp) = para();
    place(&mut view, 1, 6);
    start(&mut view, "line");
    let got = ok(
        &mut view,
        "sel.extend",
        json!({"to": {"offset": at("gggg") + 1}}),
    );
    assert_eq!(got["range"]["start"]["offset"], 0);
    assert_eq!(got["range"]["end"]["offset"], at("hhhh") + 4);
    // A position no row shows stands for its source line: the fence.
    let doc = "text\n\n```\nab\n```\n";
    let (mut view, _tmp) = selecting(doc, "f.md", W, H);
    place(&mut view, 1, 1);
    start(&mut view, "line");
    ok(
        &mut view,
        "sel.extend",
        json!({"to": {"line": 3, "col": 2}}),
    );
    assert_eq!(selected(&mut view).as_deref(), Some("text\n\n```\n"));
}

#[test]
fn y_copies_the_rows_and_leaves_the_mode() {
    let (mut view, _tmp) = para();
    place(&mut view, 2, 11);
    key(&mut view, "V");
    key(&mut view, "j");
    key(&mut view, "y");
    // The whole lines, also what of them is on the row above.
    assert_eq!(copied(), ["dddd eeee ffff gggg\nhhhh iiii\n"]);
    assert!(report(&mut view).get("col").is_none(), "the mode is left");
}

// ---- sel.start turns the column cursor on ----------------------------------

#[test]
fn sel_start_by_lines_from_the_document_enters_the_mode_on_the_cursor_s_row() {
    let (mut view, _tmp) = para();
    ok(&mut view, "view.scroll", json!({"unit": "line"}));
    assert_eq!(index(&mut view), 1, "the second row of the paragraph");
    assert!(report(&mut view).get("col").is_none());
    start(&mut view, "line");
    assert_eq!(here(&mut view), (2, 6), "on the row's first character");
    assert_selected(
        &mut view,
        (at("eeee"), at("hhhh") + 4),
        "eeee ffff gggg\nhhhh",
    );
    let fed = ok(&mut view, "keys.feed", json!({"keys": "j"}));
    assert_eq!(
        fed["dispatched"][0]["command"], "view.goto direction=next target=row",
        "the context is `cursor`"
    );
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("eeee ffff gggg\nhhhh iiii\n")
    );
}

#[test]
fn sel_start_by_characters_from_the_document_anchors_at_the_row_s_first_character() {
    let (mut view, _tmp) = para();
    ok(&mut view, "view.scroll", json!({"unit": "line"}));
    start(&mut view, "char");
    assert_eq!(here(&mut view), (2, 6));
    assert_selected(&mut view, (at("eeee"), at("eeee") + 1), "e");
    next(&mut view, "word_end");
    assert_eq!(selected(&mut view).as_deref(), Some("eeee"));
}

#[test]
fn sel_start_with_the_column_on_anchors_where_the_cursor_is_and_moves_nothing() {
    let (mut view, _tmp) = para();
    place(&mut view, 2, 11);
    start(&mut view, "char");
    assert_eq!(here(&mut view), (2, 11));
    assert_selected(&mut view, (at("ffff"), at("ffff") + 1), "f");
}

#[test]
fn sel_start_on_a_selection_the_mouse_made_keeps_it_and_puts_the_cursor_at_its_end() {
    let (mut view, _tmp) = para();
    drag(&mut view, (6, 2), (3, 3));
    assert_eq!(selected(&mut view).as_deref(), Some("bbbb cccc\ndddd eee"));
    assert!(report(&mut view).get("col").is_none(), "outside the mode");
    start(&mut view, "char");
    assert_eq!(here(&mut view), (2, 8), "the third e, where the drag ended");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("bbbb cccc\ndddd eee"),
        "the selection stands"
    );
    next(&mut view, "char");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("bbbb cccc\ndddd eeee"),
        "and is the cursor mode's now"
    );
    start(&mut view, "line");
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh")
    );
    assert_eq!(top(&mut view), 0);
}

#[test]
fn a_selection_the_mouse_made_outside_the_mode_is_moved_by_the_pager_s_keys_as_before() {
    let (mut view, _tmp) = para();
    drag(&mut view, (6, 2), (3, 3));
    let fed = ok(&mut view, "keys.feed", json!({"keys": "j"}));
    assert_eq!(
        fed["dispatched"][0]["command"], "view.scroll unit=line",
        "the context is `select`, which falls through to the document"
    );
    assert!(report(&mut view).get("col").is_none());
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("bbbb cccc\ndddd e"),
        "the free end is the start of the cursor line's text"
    );
}

// ---- the text stays put ------------------------------------------------------

/// Thirty paragraphs of three source lines, each drawn joined on two
/// rows at 20 columns, with an empty line between them.
fn long() -> String {
    (1..=30)
        .map(|n| format!("p{n:02} aaaa bbbb\ncccc dddd eeee\nffff gggg\n\n"))
        .collect()
}

/// The screen row (1-based) that shows the selection's first character.
fn first_row(view: &mut EventLoop) -> Option<u16> {
    let (start, _) = sel_range(view)?;
    (2..H).find(|&y| (1..=W).any(|x| source_offset(view.view_mut(), x, y) == Some(start)))
}

#[test]
fn entering_the_mode_with_v_or_shift_v_leaves_the_top_where_it_was() {
    for entry in ["v", "V"] {
        for line in [1, 30, 61, 119] {
            let (mut view, _tmp) = selecting(&long(), "long.md", W, H);
            ok(
                &mut view,
                "view.goto",
                json!({"target": "line", "value": line}),
            );
            ok(
                &mut view,
                "view.scroll",
                json!({"unit": "line", "count": 3}),
            );
            let was = (top(&mut view), index(&mut view));
            key(&mut view, entry);
            assert!(report(&mut view).get("col").is_some(), "{entry} {line}");
            assert_eq!((top(&mut view), index(&mut view)), was, "{entry} {line}");
        }
    }
}

#[test]
fn while_rows_are_added_the_selection_s_first_row_stays_where_it_is_on_the_screen() {
    let (mut view, _tmp) = selecting(&long(), "long.md", W, H);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 41}),
    );
    // The first row of the next paragraph, the fourth row of the ten.
    ok(&mut view, "view.cursor", json!({"line": 45}));
    let (first, index) = (top(&mut view), index(&mut view));
    assert_eq!(index - first, 3, "the cursor line is on the fourth row");
    key(&mut view, "V");
    let started = first_row(&mut view).expect("the selection starts on screen");
    assert_eq!(u64::from(started), index - first + 2);

    // Six rows down to the last row of the ten: nothing scrolls.
    for step in 1..=6 {
        key(&mut view, "j");
        assert_eq!(top(&mut view), first, "step {step}");
        assert_eq!(first_row(&mut view), Some(started), "step {step}");
        assert_eq!(num(&report(&mut view), "index") as u64, index + step);
    }
    // From there the view follows, a row a step, and the start with it.
    for step in 1..=2 {
        key(&mut view, "j");
        assert_eq!(top(&mut view), first + step, "step {step}");
        assert_eq!(
            first_row(&mut view),
            Some(started - u16::try_from(step).unwrap()),
            "step {step}"
        );
    }
    // Back up, the text stays again until the cursor is on the first row.
    for step in 1..=9 {
        key(&mut view, "k");
        assert_eq!(top(&mut view), first + 2, "step {step} up");
    }
    key(&mut view, "k");
    assert_eq!(top(&mut view), first + 1);
}

#[test]
fn every_row_added_by_j_is_one_more_row_of_the_screen_s_text() {
    let (mut view, _tmp) = selecting(&long(), "long.md", W, H);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 41}),
    );
    key(&mut view, "V");
    let rows = screen(&mut view);
    let mut shown = String::new();
    for step in 0..6 {
        if step > 0 {
            key(&mut view, "j");
        }
        shown.push_str(&rows[1 + step]);
        let text = selected(&mut view).unwrap();
        let drawn: String = text.split_whitespace().collect();
        let wanted: String = shown.split_whitespace().collect();
        assert_eq!(drawn, wanted, "after {step} rows");
    }
}
