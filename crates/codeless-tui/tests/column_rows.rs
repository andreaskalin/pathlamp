//! `view.goto target=row` (P48): the column cursor goes to the row
//! drawn below or above and keeps its sticky column; the rows of one
//! wrapped source line are rows like any other, an empty line is a row
//! to stand on, and a frame row, a rule and the blank line the layout
//! puts between two blocks are stepped over. The keys are `j` and `k`
//! in the mode, in the three profiles.
//!
//! A position is `(line, col)` as `view.cursor` reports it: the source
//! line and the column on it in characters, both from 1.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::{Value, json};

/// Source lines (from 1): 1 a paragraph drawn on two rows at 20
/// columns, 2 blank, 3 `xy`, 4 blank, 5 the fence, 6 `ab`, 7 an empty
/// line of the code, 8 `cd`, 9 the closing fence, 10 blank, 11 a
/// thematic break, 12 blank, 13 `| a | b |`, 14 the rule, 15
/// `| c | d |`.
const DOC: &str = "aaaa bbbb cccc dddd eeee ffff gggg\n\nxy\n\n```\nab\n\ncd\n```\n\n---\n\n| a | b |\n|---|---|\n| c | d |\n";
const W: u16 = 20;
const H: u16 = 24;

fn doc_view() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(DOC, "rows.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "aaaa bbbb cccc dddd");
    assert_eq!(rows[2], "eeee ffff gggg");
    assert_eq!(rows[4], "xy");
    assert!(rows[6].starts_with('┌'), "{rows:?}");
    assert!(rows[7].starts_with("│ ab"), "{rows:?}");
    assert!(rows[8].starts_with("│   "), "{rows:?}");
    assert!(rows[10].starts_with('└'), "{rows:?}");
    assert!(rows[12].starts_with('─'), "{rows:?}");
    assert_eq!(rows[14], " a │ b");
    assert!(rows[15].starts_with('─'), "{rows:?}");
    (view, tmp)
}

fn row(view: &mut EventLoop, dir: &str, count: i64) -> Pos {
    go(view, "row", dir, count)
}

/// The layout line the cursor is on, from 0.
fn index(view: &mut EventLoop) -> usize {
    num(&report(view), "index")
}

#[test]
fn row_goes_to_the_row_below_and_keeps_the_column_over_rows_of_other_lengths() {
    let (mut view, _tmp) = doc_view();
    // The second d of `dddd`, drawn in column 17 of the first row.
    place(&mut view, 1, 17);
    assert_eq!(
        row(&mut view, "next", 1),
        (1, 34),
        "the second row of the same source line is shorter: its last g"
    );
    assert_eq!(index(&mut view), 1);
    assert_eq!(row(&mut view, "next", 1), (2, 1), "the empty line");
    assert_eq!(index(&mut view), 2);
    assert_eq!(row(&mut view, "next", 1), (3, 2), "the y of `xy`");
    assert_eq!(row(&mut view, "next", 1), (4, 1));
    assert_eq!(
        row(&mut view, "next", 1),
        (6, 2),
        "over the top of the frame"
    );
    assert_eq!(row(&mut view, "next", 1), (7, 1), "the code's empty line");
    assert_eq!(index(&mut view), 7);
    assert_eq!(row(&mut view, "next", 1), (8, 2));
    assert_eq!(
        row(&mut view, "next", 1),
        (10, 1),
        "over the bottom of the frame"
    );
    assert_eq!(
        row(&mut view, "next", 1),
        (12, 1),
        "over the thematic break"
    );
    assert_eq!(row(&mut view, "next", 1), (13, 7), "the b of the table");
    assert_eq!(row(&mut view, "next", 1), (15, 7), "over the table's rule");
    // Back on the long row the cursor is in its column again.
    assert_eq!(row(&mut view, "prev", 11), (1, 17));
    assert_eq!(index(&mut view), 0);
    assert_eq!(highlight(&view, W, H), vec![(17, 2)]);
}

#[test]
fn row_prev_is_the_same_walk_upwards() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 15, 3);
    let walked: Vec<Pos> = (0..11).map(|_| row(&mut view, "prev", 1)).collect();
    assert_eq!(
        walked,
        [
            (13, 3),
            (12, 1),
            (10, 1),
            (8, 1),
            (7, 1),
            (6, 1),
            (4, 1),
            (3, 2),
            (2, 1),
            (1, 22),
            (1, 2),
        ],
        "the c is drawn in column 2: the second character of a row is there"
    );
}

#[test]
fn row_stops_at_the_first_and_the_last_row_and_a_count_goes_as_far_as_there_is() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 3);
    assert_eq!(row(&mut view, "prev", 1), (1, 3), "nothing above");
    assert_eq!(row(&mut view, "next", 3), (3, 2));
    assert_eq!(row(&mut view, "next", 500), (15, 3));
    assert_eq!(row(&mut view, "next", 1), (15, 3), "nothing below");
    assert_eq!(row(&mut view, "prev", 500), (1, 3));
    assert_eq!(row(&mut view, "next", 0), (1, 3), "a count of zero");
    assert_eq!(
        row(&mut view, "prev", -2),
        (2, 1),
        "a negative count the other way"
    );
}

#[test]
fn row_leaves_the_offset_of_the_character_it_stands_on_to_the_selection() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 17);
    row(&mut view, "next", 1);
    assert_eq!(num(&report(&mut view), "offset"), offset_of(DOC, 1, 34));
    row(&mut view, "next", 1);
    assert_eq!(
        num(&report(&mut view), "offset"),
        line_start(DOC, 2),
        "on an empty line it is the line's start"
    );
}

#[test]
fn a_sideways_motion_after_row_starts_from_where_the_cursor_is_drawn() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 17);
    row(&mut view, "next", 1);
    assert_eq!(prev(&mut view, "char"), (1, 33));
    // The column is the one it was moved to now.
    assert_eq!(row(&mut view, "prev", 1), (1, 13));
    row(&mut view, "next", 2);
    assert_eq!(here(&mut view), (2, 1));
    assert_eq!(
        next(&mut view, "char"),
        (3, 1),
        "from the empty line on to the next character"
    );
}

#[test]
fn the_blank_line_the_layout_puts_under_a_heading_is_a_row_to_stand_on() {
    let (mut view, _tmp) = selecting("# Head\ntext\n\n> quote\n>\n> more\n", "h.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "# Head");
    assert_eq!(rows[2], "");
    assert_eq!(rows[3], "text");
    assert_eq!(rows[6], "│");
    place(&mut view, 1, 3);
    assert_eq!(
        row(&mut view, "next", 1),
        (2, 1),
        "the blank stands for the start of the line below it"
    );
    assert_eq!(index(&mut view), 1);
    assert_eq!(row(&mut view, "next", 1), (2, 3));
    assert_eq!(index(&mut view), 2);
    assert_eq!(row(&mut view, "next", 1), (3, 1), "an empty source line");
    assert_eq!(row(&mut view, "next", 1), (4, 3));
    assert_eq!(
        row(&mut view, "next", 1),
        (5, 1),
        "the empty line of the quote"
    );
    assert_eq!(index(&mut view), 5);
    assert_eq!(row(&mut view, "next", 1), (6, 3));
    assert_eq!(row(&mut view, "prev", 6), (1, 3));
}

#[test]
fn with_the_column_off_row_is_error_1002_view_no_column() {
    let (mut view, _tmp) = doc_view();
    let params = json!({"target": "row", "direction": "next"});
    let error = dispatch(&mut view, "view.goto", params.clone()).unwrap_err();
    assert!(is_no_column(&error), "{error}");
    assert_eq!(top(&mut view), 0);
    column_on(&mut view);
    ok(&mut view, "view.goto", params.clone());
    column_off(&mut view);
    let error = dispatch(&mut view, "view.goto", params).unwrap_err();
    assert!(is_no_column(&error), "{error}");
}

#[test]
fn row_needs_a_direction_as_the_other_motions_do() {
    let (mut view, _tmp) = doc_view();
    column_on(&mut view);
    let error: Value = dispatch(&mut view, "view.goto", json!({"target": "row"})).unwrap_err();
    assert_eq!(error["code"], -32602, "{error}");
    assert_eq!(error["data"]["kind"], "view.no_direction", "{error}");
}

#[test]
fn row_answers_as_the_other_targets_do_with_the_top_and_its_line() {
    let (mut view, _tmp) = doc_view();
    place(&mut view, 1, 1);
    let got = ok(
        &mut view,
        "view.goto",
        json!({"target": "row", "direction": "next"}),
    );
    assert_eq!(got, json!({"top": 0, "line": 1}));
}

#[test]
fn j_and_k_move_the_cursor_a_row_in_the_mode_in_the_three_profiles() {
    for name in ["vi", "emacs", "less"] {
        let (mut view, _tmp) = doc_view();
        ok(&mut view, "keys.profile", json!({ "name": name }));
        place(&mut view, 1, 17);
        key(&mut view, "j");
        assert_eq!(here(&mut view), (1, 34), "{name}");
        key(&mut view, "j");
        key(&mut view, "j");
        assert_eq!(here(&mut view), (3, 2), "{name}");
        key(&mut view, "k");
        assert_eq!(here(&mut view), (2, 1), "{name}");
        key(&mut view, "up");
        assert_eq!(here(&mut view), (1, 34), "{name}");
        key(&mut view, "down");
        assert_eq!(here(&mut view), (2, 1), "{name}");
        key(&mut view, "3");
        key(&mut view, "k");
        assert_eq!(here(&mut view), (1, 17), "{name}: a count");
        assert_eq!(top(&mut view), 0, "{name}");
    }
}

#[test]
fn outside_the_mode_j_and_k_are_the_pager_s_scroll() {
    let text: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    for name in ["vi", "emacs", "less"] {
        let (mut view, _tmp) = selecting(&text, "long.txt", 30, 10);
        ok(&mut view, "keys.profile", json!({ "name": name }));
        // The first two steps walk the cursor to the margin; the view
        // scrolls on the two after.
        for _ in 0..4 {
            key(&mut view, "j");
        }
        assert_eq!(top(&mut view), 2, "{name}");
        key(&mut view, "k");
        assert_eq!(top(&mut view), 1, "{name}");
    }
}
