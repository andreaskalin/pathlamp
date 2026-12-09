//! `view.goto target=char|line_start|line_end` on the column cursor,
//! the column being off, the targets `view.goto` had before, the sticky
//! column, and the cursor staying on text in a table cell and a code
//! block with a gutter. Words are in `column_motions_words.rs`, `find`
//! and `till` in `column_motions_find.rs`.
//!
//! The cursor stands on a unit the view draws. `char` steps over units:
//! a wide character is one step; markup that is not drawn is none; from
//! the last unit of a line it goes to the first unit of the next line
//! that has one (not over a blank line, a rule or the frame of a code
//! block, which draw no text), and the other way round.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::{Value, json};

/// Source lines (from 1): 1 `see **bold** end`, 2 blank, 3 `日本 é`,
/// 4 blank, 5 `éx y` (the e with a combining accent), 6 blank,
/// 7 `- item one`, 8 blank, 9 `# Head`, 10 blank, 11 the fence,
/// 12 `ab`, 13 `cd`, 14 the closing fence, 15 blank, 16 `| a | b |`,
/// 17 the rule, 18 `| 日 | c |`.
const DOC: &str = "see **bold** end\n\n日本 é\n\ne\u{301}x y\n\n- item one\n\n# Head\n\n```\nab\ncd\n```\n\n| a | b |\n|---|---|\n| 日 | c |\n";
const W: u16 = 40;
const H: u16 = 24;

fn doc_view() -> (EventLoop, tempfile::TempDir) {
    selecting(DOC, "doc.md", W, H)
}

/// The unit the cursor is on is the only one drawn reversed, in the
/// cells that show it.
fn lit(view: &EventLoop) -> Vec<(u16, u16)> {
    highlight(view, W, H)
}

// ---- char -------------------------------------------------------------

#[test]
fn char_next_steps_over_the_units_of_a_line_and_not_over_hidden_markup() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 1);
    // s e e space, then the b: the two stars draw nothing.
    assert_eq!(next(&mut view, "char"), (1, 2));
    assert_eq!(next(&mut view, "char"), (1, 3));
    assert_eq!(next(&mut view, "char"), (1, 4));
    assert_eq!(next(&mut view, "char"), (1, 7));
    assert_eq!(lit(&view), vec![(5, 2)]);
    // b o l d, then the space after the two hidden stars.
    assert_eq!(next(&mut view, "char"), (1, 8));
    assert_eq!(next(&mut view, "char"), (1, 9));
    assert_eq!(next(&mut view, "char"), (1, 10));
    assert_eq!(next(&mut view, "char"), (1, 13));
    assert_eq!(next(&mut view, "char"), (1, 14));
}

#[test]
fn char_prev_is_the_same_walk_backwards() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 14);
    assert_eq!(prev(&mut view, "char"), (1, 13));
    assert_eq!(prev(&mut view, "char"), (1, 10));
    assert_eq!(prev(&mut view, "char"), (1, 9));
    place(&mut view, 1, 7);
    assert_eq!(prev(&mut view, "char"), (1, 4));
    assert_eq!(prev(&mut view, "char"), (1, 3));
}

#[test]
fn char_with_a_count_steps_that_many_units() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 1);
    assert_eq!(go(&mut view, "char", "next", 3), (1, 4));
    assert_eq!(go(&mut view, "char", "next", 4), (1, 10), "7, 8, 9, 10");
    assert_eq!(go(&mut view, "char", "prev", 2), (1, 8));
    place(&mut view, 1, 14);
    assert_eq!(
        go(&mut view, "char", "next", 4),
        (3, 2),
        "15, 16, then the next line's first unit and its second"
    );
    assert_eq!(go(&mut view, "char", "prev", 2), (1, 16));
}

#[test]
fn a_wide_character_is_one_step_and_so_is_a_combining_sequence() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 3, 1);
    assert_eq!(lit(&view), vec![(1, 4), (2, 4)]);
    assert_eq!(next(&mut view, "char"), (3, 2));
    assert_eq!(lit(&view), vec![(3, 4), (4, 4)]);
    assert_eq!(next(&mut view, "char"), (3, 3), "the space");
    assert_eq!(next(&mut view, "char"), (3, 4), "the e with the accent");
    assert_eq!(prev(&mut view, "char"), (3, 3));
    assert_eq!(prev(&mut view, "char"), (3, 2));
    assert_eq!(prev(&mut view, "char"), (3, 1));
    // `e` + U+0301 is the cluster of characters 1 and 2; the `x` is 3.
    place(&mut view, 5, 1);
    assert_eq!(next(&mut view, "char"), (5, 3));
    assert_eq!(lit(&view), vec![(2, 6)]);
    assert_eq!(prev(&mut view, "char"), (5, 1));
    assert_eq!(lit(&view), vec![(1, 6)]);
}

#[test]
fn the_cursor_s_offset_is_the_start_of_the_unit_it_stands_on() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 5, 1);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "char", "direction": "next"}),
    );
    assert_eq!(num(&report(&mut view), "offset"), offset_of(DOC, 5, 3));
}

#[test]
fn from_the_end_of_a_line_char_goes_to_the_first_unit_of_the_next_line_that_has_one() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 16);
    assert_eq!(next(&mut view, "char"), (3, 1), "over the blank line 2");
    place(&mut view, 3, 4);
    assert_eq!(next(&mut view, "char"), (5, 1));
    place(&mut view, 5, 5);
    assert_eq!(
        next(&mut view, "char"),
        (7, 3),
        "the list marker is not a unit"
    );
    place(&mut view, 7, 10);
    assert_eq!(next(&mut view, "char"), (9, 3), "the hash is not a unit");
    place(&mut view, 9, 6);
    assert_eq!(
        next(&mut view, "char"),
        (12, 1),
        "over a blank line and the opening fence"
    );
    assert_eq!(lit(&view), vec![(3, 14)]);
    place(&mut view, 12, 2);
    assert_eq!(next(&mut view, "char"), (13, 1));
    place(&mut view, 13, 2);
    assert_eq!(
        next(&mut view, "char"),
        (16, 3),
        "over the closing fence and a blank line"
    );
}

#[test]
fn from_the_start_of_a_line_char_prev_goes_to_the_last_unit_of_the_line_before() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 3, 1);
    assert_eq!(prev(&mut view, "char"), (1, 16));
    place(&mut view, 5, 1);
    assert_eq!(prev(&mut view, "char"), (3, 4));
    place(&mut view, 7, 3);
    assert_eq!(prev(&mut view, "char"), (5, 5));
    place(&mut view, 9, 3);
    assert_eq!(prev(&mut view, "char"), (7, 10));
    place(&mut view, 12, 1);
    assert_eq!(prev(&mut view, "char"), (9, 6));
    place(&mut view, 16, 3);
    assert_eq!(prev(&mut view, "char"), (13, 2));
}

#[test]
fn char_goes_over_a_thematic_break_and_over_a_line_that_draws_nothing() {
    let (mut view, _tmp) = selecting("above\n\n---\n\nbelow\n", "doc.md", 40, 12);
    assert!(screen(&mut view)[3].starts_with('─'));
    place(&mut view, 1, 5);
    assert_eq!(next(&mut view, "char"), (5, 1));
    assert_eq!(prev(&mut view, "char"), (1, 5));
}

#[test]
fn from_a_line_that_draws_nothing_char_goes_to_the_nearest_line_with_a_unit() {
    let (mut view, _tmp) = doc_view();
    column_on(&mut view);
    ok(&mut view, "view.cursor", json!({"line": 2}));
    assert_eq!(here(&mut view), (2, 1));
    assert_eq!(next(&mut view, "char"), (3, 1));
    ok(&mut view, "view.cursor", json!({"line": 2}));
    assert_eq!(prev(&mut view, "char"), (1, 16));
}

#[test]
fn char_over_a_table_goes_from_cell_to_cell_and_row_to_row_on_the_text() {
    let (mut view, _tmp) = doc_view();
    assert!(screen(&mut view)[17].starts_with(" a  │ b"));
    place(&mut view, 16, 3);
    assert_eq!(lit(&view), vec![(2, 18)]);
    assert_eq!(
        next(&mut view, "char"),
        (16, 7),
        "the padding and the bar are no step"
    );
    assert_eq!(lit(&view), vec![(7, 18)]);
    assert_eq!(next(&mut view, "char"), (18, 3), "over the rule");
    assert_eq!(lit(&view), vec![(2, 20), (3, 20)]);
    assert_eq!(
        next(&mut view, "char"),
        (18, 7),
        "one step over the wide character"
    );
    assert_eq!(prev(&mut view, "char"), (18, 3));
    assert_eq!(prev(&mut view, "char"), (16, 7));
    assert_eq!(prev(&mut view, "char"), (16, 3));
}

#[test]
fn in_a_code_block_with_a_gutter_the_cursor_stays_on_the_code() {
    let (mut view, _tmp) = doc_view();
    toggle(&mut view, "view.code_line_numbers");
    assert!(screen(&mut view)[13].starts_with("│ 1 ab"));
    place(&mut view, 12, 1);
    assert_eq!(lit(&view), vec![(5, 14)]);
    assert_eq!(next(&mut view, "char"), (12, 2));
    assert_eq!(lit(&view), vec![(6, 14)]);
    assert_eq!(next(&mut view, "char"), (13, 1));
    assert_eq!(lit(&view), vec![(5, 15)], "not on the gutter's 2");
    assert_eq!(prev(&mut view, "char"), (12, 2));
    assert_eq!(prev(&mut view, "char"), (12, 1));
    assert_eq!(
        prev(&mut view, "char"),
        (9, 6),
        "over the fence and not on the gutter"
    );
    place(&mut view, 13, 1);
    assert_eq!(edge(&mut view, "line_end"), (13, 2));
    assert_eq!(lit(&view), vec![(6, 15)]);
    assert_eq!(edge(&mut view, "line_start"), (13, 1));
    assert_eq!(lit(&view), vec![(5, 15)]);
}

#[test]
fn at_the_first_and_the_last_unit_of_the_document_a_motion_does_nothing() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 1);
    assert_eq!(prev(&mut view, "char"), (1, 1));
    assert_eq!(go(&mut view, "char", "prev", 5), (1, 1));
    assert_eq!(lit(&view), vec![(1, 2)]);
    place(&mut view, 18, 7);
    assert_eq!(next(&mut view, "char"), (18, 7));
    assert_eq!(go(&mut view, "char", "next", 5), (18, 7));
    assert_eq!(lit(&view), vec![(7, 20)]);
}

#[test]
fn a_count_beyond_the_end_goes_as_far_as_there_is() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 1);
    assert_eq!(go(&mut view, "char", "next", 1000), (18, 7));
    assert_eq!(go(&mut view, "char", "prev", 1000), (1, 1));
}

#[test]
fn char_next_then_char_prev_returns_to_the_unit_it_left() {
    let (mut view, _tmp) = doc_view();
    for (line, col) in [
        (1, 1),
        (1, 4),
        (1, 10),
        (1, 16),
        (3, 1),
        (3, 4),
        (5, 1),
        (5, 3),
        (7, 10),
        (9, 6),
        (12, 2),
        (13, 1),
        (16, 3),
        (16, 7),
        (18, 3),
    ] {
        let start = place(&mut view, line, col);
        let moved = next(&mut view, "char");
        assert_ne!(moved, start, "{start:?} is not the last unit");
        assert_eq!(
            prev(&mut view, "char"),
            start,
            "from {start:?} via {moved:?}"
        );
    }
}

#[test]
fn the_view_follows_the_cursor_when_char_leaves_the_screen() {
    let text: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    let (mut view, _tmp) = selecting(&text, "long.txt", 30, 10);
    place(&mut view, 1, 1);
    assert_eq!(go(&mut view, "char", "next", 8 * 40), (40, 7));
    let (first, index) = (
        mouse_common::top(&mut view),
        num(&report(&mut view), "index"),
    );
    assert!(
        first as usize <= index && index < first as usize + 8,
        "{first} {index}"
    );
    assert_eq!(go(&mut view, "char", "prev", 8 * 40), (1, 1));
    let (first, index) = (
        mouse_common::top(&mut view),
        num(&report(&mut view), "index"),
    );
    assert!(
        first as usize <= index && index < first as usize + 8,
        "{first} {index}"
    );
}

// ---- line_start and line_end -------------------------------------------

#[test]
fn line_start_and_line_end_go_to_the_first_and_the_last_unit_drawn() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 9);
    assert_eq!(edge(&mut view, "line_end"), (1, 16));
    assert_eq!(lit(&view), vec![(12, 2)]);
    assert_eq!(edge(&mut view, "line_start"), (1, 1));
    assert_eq!(lit(&view), vec![(1, 2)]);
    place(&mut view, 3, 3);
    assert_eq!(edge(&mut view, "line_end"), (3, 4));
    assert_eq!(edge(&mut view, "line_start"), (3, 1));
    place(&mut view, 7, 6);
    assert_eq!(edge(&mut view, "line_start"), (7, 3), "not the list marker");
    assert_eq!(edge(&mut view, "line_end"), (7, 10));
    place(&mut view, 9, 4);
    assert_eq!(edge(&mut view, "line_start"), (9, 3), "not the hash");
    assert_eq!(edge(&mut view, "line_end"), (9, 6));
}

#[test]
fn hidden_markup_at_the_ends_of_a_line_is_not_a_unit_to_go_to() {
    let (mut view, _tmp) = selecting("**bold** text **end**\n\n- item\n", "doc.md", 40, 12);
    place(&mut view, 1, 12);
    assert_eq!(edge(&mut view, "line_start"), (1, 3), "the b");
    assert_eq!(edge(&mut view, "line_end"), (1, 19), "the d");
    assert_eq!(highlight(&view, 40, 12), vec![(13, 2)]);
}

#[test]
fn line_start_and_line_end_in_a_table_row_and_a_code_line() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 18, 7);
    assert_eq!(edge(&mut view, "line_start"), (18, 3));
    assert_eq!(lit(&view), vec![(2, 20), (3, 20)]);
    assert_eq!(edge(&mut view, "line_end"), (18, 7));
    assert_eq!(lit(&view), vec![(7, 20)]);
    place(&mut view, 12, 2);
    assert_eq!(edge(&mut view, "line_start"), (12, 1));
    assert_eq!(edge(&mut view, "line_end"), (12, 2));
}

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
fn on_a_wrapped_line_the_ends_are_those_of_the_row_the_cursor_is_drawn_on() {
    let (mut view, _tmp) = wrapped();
    place(&mut view, 1, 7);
    assert_eq!(report(&mut view)["index"], 0);
    assert_eq!(
        edge(&mut view, "line_end"),
        (1, 19),
        "the last d, the end of the first row"
    );
    assert_eq!(report(&mut view)["index"], 0);
    assert_eq!(highlight(&view, 20, 12), vec![(19, 2)]);
    assert_eq!(edge(&mut view, "line_end"), (1, 19), "already there");
    assert_eq!(edge(&mut view, "line_start"), (1, 1), "the first a");
    assert_eq!(report(&mut view)["index"], 0);
    assert_eq!(highlight(&view, 20, 12), vec![(1, 2)]);
    // On the second row the ends are that row's.
    place(&mut view, 1, 27);
    assert_eq!(report(&mut view)["index"], 1);
    assert_eq!(edge(&mut view, "line_start"), (1, 21), "the first e");
    assert_eq!(report(&mut view)["index"], 1);
    assert_eq!(highlight(&view, 20, 12), vec![(1, 3)]);
    assert_eq!(edge(&mut view, "line_end"), (1, 34), "the last g");
    assert_eq!(report(&mut view)["index"], 1);
    // A line that wraps without a space.
    place(&mut view, 3, 3);
    assert_eq!(edge(&mut view, "line_end"), (3, 20));
    assert_eq!(report(&mut view)["index"], 3);
    assert_eq!(edge(&mut view, "line_start"), (3, 1));
    place(&mut view, 3, 23);
    assert_eq!(edge(&mut view, "line_start"), (3, 21));
    assert_eq!(report(&mut view)["index"], 4);
    assert_eq!(edge(&mut view, "line_end"), (3, 25));
}

#[test]
fn on_a_line_that_draws_nothing_line_start_and_line_end_stay_and_are_no_error() {
    let (mut view, _tmp) = doc_view();
    column_on(&mut view);
    ok(&mut view, "view.cursor", json!({"line": 2}));
    assert_eq!(edge(&mut view, "line_start"), (2, 1));
    assert_eq!(edge(&mut view, "line_end"), (2, 1));
    ok(&mut view, "view.cursor", json!({"line": 17}));
    assert_eq!(edge(&mut view, "line_end"), (17, 1));
    assert_eq!(lit(&view), vec![]);
}

// ---- the column off ----------------------------------------------------

fn seven() -> Vec<(&'static str, Value)> {
    vec![
        ("char", json!({"direction": "next"})),
        ("word", json!({"direction": "next"})),
        ("word_end", json!({"direction": "prev"})),
        ("line_start", json!({})),
        ("line_end", json!({})),
        ("find", json!({"value": "e", "direction": "next"})),
        ("till", json!({"value": "e", "direction": "prev"})),
    ]
}

fn with_target(target: &str, params: &Value) -> Value {
    let mut params = params.clone();
    params["target"] = json!(target);
    params
}

#[test]
fn with_the_column_off_every_one_of_the_seven_is_error_1002_view_no_column() {
    let (mut view, _tmp) = doc_view();
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let before = report(&mut view);
    for (target, params) in seven() {
        let error = dispatch(&mut view, "view.goto", with_target(target, &params))
            .expect_err(&format!("{target} with the column off"));
        assert!(is_no_column(&error), "{target}: {error}");
        assert_eq!(report(&mut view), before, "{target} moved nothing");
    }
}

#[test]
fn turned_off_again_they_are_errors_again_and_a_count_makes_no_difference() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 1);
    assert_eq!(next(&mut view, "char"), (1, 2));
    column_off(&mut view);
    for (target, params) in seven() {
        let mut params = with_target(target, &params);
        params["count"] = json!(3);
        let error = dispatch(&mut view, "view.goto", params).unwrap_err();
        assert!(is_no_column(&error), "{target}: {error}");
    }
    column_on(&mut view);
    assert_eq!(next(&mut view, "char").0, 1);
}

#[test]
fn a_viewer_that_never_had_the_column_on_refuses_them_too() {
    let (mut view, _tmp) = selecting("alpha beta\n", "a.txt", 40, 8);
    for (target, params) in seven() {
        let error = dispatch(&mut view, "view.goto", with_target(target, &params)).unwrap_err();
        assert!(is_no_column(&error), "{target}: {error}");
    }
}

fn the_old_targets() -> Vec<Value> {
    vec![
        json!({"target": "bottom"}),
        json!({"target": "top"}),
        json!({"target": "line", "value": 9}),
        json!({"target": "percent", "value": 50}),
        json!({"target": "block", "direction": "next"}),
        json!({"target": "block", "direction": "next", "count": 2}),
        json!({"target": "heading", "direction": "prev"}),
        json!({"target": "heading", "direction": "next"}),
        json!({"target": "link", "direction": "next"}),
        json!({"target": "line"}),
        json!({"target": "percent"}),
    ]
}

fn run_old(view: &mut EventLoop) -> Vec<(Result<Value, Value>, Value)> {
    the_old_targets()
        .into_iter()
        .map(|params| {
            let got = dispatch(view, "view.goto", params);
            let mut rows = screen(view);
            rows.pop();
            (got, json!(rows))
        })
        .collect()
}

#[test]
fn the_targets_view_goto_had_are_what_they_were_with_the_column_off_after_use() {
    let (mut plain, _tmp) = selecting(DOC, "doc.md", 40, 12);
    let baseline = run_old(&mut plain);
    assert!(baseline.iter().any(|(got, _)| got.is_ok()));

    let (mut used, _tmp) = selecting(DOC, "doc.md", 40, 12);
    place(&mut used, 1, 1);
    next(&mut used, "char");
    go(&mut used, "char", "next", 3);
    edge(&mut used, "line_end");
    column_off(&mut used);
    assert_eq!(run_old(&mut used), baseline);
}

#[test]
fn the_targets_view_goto_had_report_the_same_with_the_column_on() {
    let (mut plain, _tmp) = selecting(DOC, "doc.md", 40, 12);
    let expected: Vec<_> = run_old(&mut plain)
        .into_iter()
        .map(|(got, _)| got)
        .collect();
    let (mut on, _tmp) = selecting(DOC, "doc.md", 40, 12);
    column_on(&mut on);
    assert_eq!(next(&mut on, "char"), (1, 2));
    let got: Vec<_> = run_old(&mut on).into_iter().map(|(got, _)| got).collect();
    assert_eq!(got, expected);
}

#[test]
fn the_old_targets_move_the_cursor_line_and_the_column_cursor_follows_as_before() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 3);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 3}),
    );
    assert_eq!(
        here(&mut view),
        (3, 2),
        "display column 2 is the second wide character"
    );
    ok(&mut view, "view.goto", json!({"target": "top"}));
    assert_eq!(here(&mut view), (1, 3));
    assert_eq!(next(&mut view, "char"), (1, 4));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 9}),
    );
    assert_eq!(here(&mut view).0, 9);
}

// ---- sticky column ------------------------------------------------------

/// Characters: a1 b2 c3 space4 d5 e6 f7 .8 g9 h10 i11 space12 x13 y14 z15.
const STICKY: &str = "abc def.ghi xyz\nx\n";

/// Moves from `from` with `motion`, then down onto the short line and
/// up again: the column the motion went to is the one the cursor comes
/// back to.
fn sticks(from: Pos, motion: &dyn Fn(&mut EventLoop) -> Pos, expected: usize) {
    let (mut view, _tmp) = selecting(STICKY, "s.txt", 40, 8);
    place(&mut view, from.0, from.1);
    assert_eq!(motion(&mut view), (1, expected));
    down(&mut view);
    assert_eq!(here(&mut view), (2, 1));
    up(&mut view);
    assert_eq!(here(&mut view), (1, expected));
}

#[test]
fn every_sideways_motion_sets_the_sticky_column() {
    sticks((1, 1), &|v| next(v, "char"), 2);
    sticks((1, 9), &|v| prev(v, "char"), 8);
    sticks((1, 1), &|v| next(v, "word"), 5);
    sticks((1, 13), &|v| prev(v, "word"), 9);
    sticks((1, 1), &|v| next(v, "word_end"), 3);
    sticks((1, 13), &|v| prev(v, "word_end"), 11);
    sticks((1, 1), &|v| edge(v, "line_end"), 15);
    sticks((1, 9), &|v| edge(v, "line_start"), 1);
    sticks((1, 1), &|v| seek(v, "find", "g", "next", 1), 9);
    sticks((1, 1), &|v| seek(v, "till", "g", "next", 1), 8);
    sticks((1, 15), &|v| seek(v, "find", "d", "prev", 1), 5);
    sticks((1, 15), &|v| seek(v, "till", "d", "prev", 1), 6);
}

#[test]
fn a_motion_that_goes_to_another_line_sets_the_sticky_column_to_where_it_landed() {
    let (mut view, _tmp) = selecting("0123456789\nab\n\nabcdefghij\n", "lines.txt", 40, 12);
    place(&mut view, 1, 8);
    assert_eq!(
        go(&mut view, "char", "next", 3),
        (2, 1),
        "9, 10 and the next line"
    );
    down(&mut view);
    down(&mut view);
    assert_eq!(here(&mut view), (4, 1), "display column 0, not 7");
    up(&mut view);
    up(&mut view);
    up(&mut view);
    assert_eq!(here(&mut view), (1, 1));
}
