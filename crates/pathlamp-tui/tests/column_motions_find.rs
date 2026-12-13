//! `view.goto target=find|till value=<char> direction=<dir> count=<n>`
//! on the column cursor.
//!
//! `find` moves onto the next (or previous) occurrence of the
//! character on the cursor's source line, `till` to the unit before (or
//! after) it. The character is compared with what is shown: markup that
//! is not drawn, a table's bars and a gutter are not found. Without an
//! occurrence nothing moves and nothing is an error.
//!
//! Pinned where the story is silent (vi's behaviour): the occurrence is
//! the one after (before) the cursor's own unit, and `count` is the
//! count-th such occurrence, none at all when there are fewer; `till`
//! goes to the unit next to the count-th occurrence, so when that is the
//! cursor's neighbour it does not move; the comparison is exact (case
//! matters).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Lines (from 1): 1 `one two one two one` (the o's at 1, 7, 9, 15, 17;
/// the t's at 5 and 13); 2 `x`; 3 `日本語x日本`; 4 `a.b.c`.
const TEXT: &str = "one two one two one\nx\n日本語x日本\na.b.c\n";

fn text_view() -> (EventLoop, tempfile::TempDir) {
    selecting(TEXT, "find.txt", 40, 12)
}

#[test]
fn find_next_moves_onto_the_next_occurrence_after_the_cursor() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "find", "o", "next", 1),
        (1, 7),
        "not the o it stands on"
    );
    assert_eq!(seek(&mut view, "find", "o", "next", 1), (1, 9));
    assert_eq!(seek(&mut view, "find", "t", "next", 1), (1, 13));
    assert_eq!(seek(&mut view, "find", "e", "next", 1), (1, 19));
    assert_eq!(highlight(&view, 40, 12), vec![(19, 2)]);
}

#[test]
fn find_prev_moves_onto_the_previous_occurrence_before_the_cursor() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 19);
    assert_eq!(seek(&mut view, "find", "o", "prev", 1), (1, 17));
    assert_eq!(seek(&mut view, "find", "o", "prev", 1), (1, 15));
    assert_eq!(seek(&mut view, "find", "t", "prev", 1), (1, 13));
    assert_eq!(seek(&mut view, "find", "t", "prev", 1), (1, 5));
}

#[test]
fn find_with_a_count_is_the_count_th_occurrence() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(seek(&mut view, "find", "o", "next", 2), (1, 9));
    place(&mut view, 1, 1);
    assert_eq!(seek(&mut view, "find", "o", "next", 4), (1, 17));
    place(&mut view, 1, 19);
    assert_eq!(seek(&mut view, "find", "o", "prev", 2), (1, 15));
    place(&mut view, 1, 19);
    assert_eq!(seek(&mut view, "find", "o", "prev", 5), (1, 1));
}

#[test]
fn find_with_fewer_occurrences_than_the_count_moves_nothing_and_is_no_error() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(seek(&mut view, "find", "o", "next", 5), (1, 1));
    assert_eq!(seek(&mut view, "till", "o", "next", 5), (1, 1));
    place(&mut view, 1, 19);
    assert_eq!(seek(&mut view, "find", "o", "prev", 6), (1, 19));
}

#[test]
fn find_without_an_occurrence_moves_nothing_and_is_no_error() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 8);
    assert_eq!(seek(&mut view, "find", "z", "next", 1), (1, 8));
    assert_eq!(seek(&mut view, "find", "z", "prev", 1), (1, 8));
    assert_eq!(seek(&mut view, "till", "z", "next", 1), (1, 8));
    assert_eq!(seek(&mut view, "till", "z", "prev", 1), (1, 8));
    assert_eq!(
        seek(&mut view, "find", "O", "next", 1),
        (1, 8),
        "case matters"
    );
    assert_eq!(highlight(&view, 40, 12), vec![(8, 2)]);
}

#[test]
fn at_the_last_occurrence_nothing_happens() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 17);
    assert_eq!(seek(&mut view, "find", "o", "next", 1), (1, 17));
    place(&mut view, 1, 1);
    assert_eq!(seek(&mut view, "find", "o", "prev", 1), (1, 1));
}

#[test]
fn a_space_is_a_character_that_can_be_found() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(seek(&mut view, "find", " ", "next", 1), (1, 4));
    assert_eq!(seek(&mut view, "find", " ", "next", 2), (1, 12));
}

#[test]
fn till_next_stops_on_the_unit_before_the_occurrence() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(seek(&mut view, "till", "t", "next", 1), (1, 4));
    assert_eq!(highlight(&view, 40, 12), vec![(4, 2)]);
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "till", "t", "next", 2),
        (1, 12),
        "before the second t"
    );
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "till", "e", "next", 3),
        (1, 18),
        "before the third e, the last letter"
    );
}

#[test]
fn till_prev_stops_on_the_unit_after_the_occurrence() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 19);
    assert_eq!(seek(&mut view, "till", "t", "prev", 1), (1, 14));
    place(&mut view, 1, 19);
    assert_eq!(seek(&mut view, "till", "t", "prev", 2), (1, 6));
}

#[test]
fn till_the_neighbour_does_not_move() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 4);
    assert_eq!(seek(&mut view, "till", "t", "next", 1), (1, 4));
    place(&mut view, 1, 14);
    assert_eq!(seek(&mut view, "till", "t", "prev", 1), (1, 14));
}

#[test]
fn find_and_till_stay_on_the_cursor_s_source_line() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "find", "x", "next", 1),
        (1, 1),
        "the x is on line 2"
    );
    place(&mut view, 2, 1);
    assert_eq!(seek(&mut view, "find", "o", "prev", 1), (2, 1));
    assert_eq!(
        seek(&mut view, "find", "x", "next", 1),
        (2, 1),
        "only the one it stands on"
    );
    assert_eq!(seek(&mut view, "till", "a", "next", 1), (2, 1));
}

#[test]
fn wide_characters_are_found_and_stepped_by_one_unit() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 3, 1);
    assert_eq!(seek(&mut view, "find", "本", "next", 1), (3, 2));
    assert_eq!(seek(&mut view, "find", "本", "next", 1), (3, 6));
    assert_eq!(seek(&mut view, "find", "本", "prev", 1), (3, 2));
    place(&mut view, 3, 1);
    assert_eq!(seek(&mut view, "find", "x", "next", 1), (3, 4));
    place(&mut view, 3, 1);
    assert_eq!(
        seek(&mut view, "till", "日", "next", 1),
        (3, 4),
        "before the second 日"
    );
    place(&mut view, 3, 6);
    assert_eq!(
        seek(&mut view, "till", "日", "prev", 1),
        (3, 6),
        "the neighbour"
    );
    assert_eq!(seek(&mut view, "till", "日", "prev", 2), (3, 2));
    assert_eq!(highlight(&view, 40, 12), vec![(3, 4), (4, 4)]);
}

/// A wide character before the match: the columns are those of the
/// source line, not of the screen.
#[test]
fn a_column_after_wide_characters_is_counted_in_characters() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 3, 5);
    assert_eq!(seek(&mut view, "find", "本", "next", 1), (3, 6));
    assert_eq!(seek(&mut view, "find", "語", "prev", 1), (3, 3));
}

#[test]
fn the_character_is_compared_with_what_is_shown_not_with_the_markup() {
    let (mut view, _tmp) = selecting("see **bold** end\n", "doc.md", 40, 8);
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "find", "*", "next", 1),
        (1, 1),
        "the stars are not drawn"
    );
    assert_eq!(seek(&mut view, "till", "*", "next", 1), (1, 1));
    assert_eq!(seek(&mut view, "find", "b", "next", 1), (1, 7));
    assert_eq!(
        seek(&mut view, "find", "e", "next", 1),
        (1, 14),
        "past the hidden markup"
    );
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "till", "b", "next", 1),
        (1, 4),
        "the unit before the b is the space"
    );
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "till", "e", "next", 3),
        (1, 13),
        "the third e, the one of end, after a space"
    );
    place(&mut view, 1, 16);
    assert_eq!(seek(&mut view, "find", "d", "prev", 1), (1, 10));
    place(&mut view, 1, 16);
    assert_eq!(
        seek(&mut view, "till", "d", "prev", 1),
        (1, 13),
        "the unit after the d is the space"
    );
}

#[test]
fn find_and_till_stay_on_the_row_of_a_wrapped_source_line() {
    let (mut view, _tmp) = selecting(
        "aaaa bbbb cccc dddd eeee ffff gggg\n\nshort\n",
        "w.md",
        20,
        12,
    );
    assert_eq!(screen(&mut view)[2], "eeee ffff gggg");
    place(&mut view, 1, 1);
    assert_eq!(
        seek(&mut view, "find", "g", "next", 1),
        (1, 1),
        "the g is on the row below"
    );
    assert_eq!(seek(&mut view, "till", "e", "next", 1), (1, 1));
    assert_eq!(seek(&mut view, "find", "d", "next", 4), (1, 19));
    assert_eq!(report(&mut view)["index"], 0);
    assert_eq!(highlight(&view, 20, 12), vec![(19, 2)]);
    // On the second row the row above is not looked at.
    place(&mut view, 1, 34);
    assert_eq!(report(&mut view)["index"], 1);
    assert_eq!(seek(&mut view, "find", "b", "prev", 1), (1, 34));
    assert_eq!(seek(&mut view, "till", "a", "prev", 1), (1, 34));
    assert_eq!(seek(&mut view, "find", "e", "prev", 1), (1, 24));
    assert_eq!(seek(&mut view, "till", "e", "prev", 3), (1, 22));
    assert_eq!(seek(&mut view, "find", "g", "next", 2), (1, 32));
    assert_eq!(report(&mut view)["index"], 1);
    assert_eq!(highlight(&view, 20, 12), vec![(12, 3)]);
}

#[test]
fn find_in_a_code_block_a_table_cell_and_a_gutter_stays_on_text() {
    let doc = "```\nab\n```\n\n| 日 | c |\n|---|---|\n| d | e |\n";
    let (mut view, _tmp) = selecting(doc, "doc.md", 40, 14);
    place(&mut view, 2, 1);
    assert_eq!(seek(&mut view, "find", "b", "next", 1), (2, 2));
    place(&mut view, 5, 3);
    assert_eq!(seek(&mut view, "find", "c", "next", 1), (5, 7));
    place(&mut view, 5, 3);
    assert_eq!(
        seek(&mut view, "find", "|", "next", 1),
        (5, 3),
        "a bar is not drawn from the source"
    );
    assert_eq!(
        seek(&mut view, "find", "-", "next", 1),
        (5, 3),
        "nor the rule"
    );
    toggle(&mut view, "view.code_line_numbers");
    assert!(screen(&mut view)[2].starts_with("│ 1 ab"));
    place(&mut view, 2, 1);
    assert_eq!(
        seek(&mut view, "find", "1", "next", 1),
        (2, 1),
        "the gutter's number is not text"
    );
    assert_eq!(seek(&mut view, "find", "b", "next", 1), (2, 2));
    assert_eq!(highlight(&view, 40, 14), vec![(6, 3)]);
}

#[test]
fn find_and_till_with_the_cursor_on_a_line_that_draws_nothing_do_nothing() {
    let (mut view, _tmp) = selecting("abc\n\nabc\n", "doc.txt", 40, 8);
    column_on(&mut view);
    ok(&mut view, "view.cursor", json!({"line": 2}));
    assert_eq!(seek(&mut view, "find", "a", "next", 1), (2, 1));
    assert_eq!(seek(&mut view, "till", "c", "next", 1), (2, 1));
}
