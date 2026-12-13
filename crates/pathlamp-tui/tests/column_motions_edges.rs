//! The edges of the column cursor's motions that the other files leave
//! open: what `view.goto` says to parameters that are missing or wrong
//! for `char`, `word`, `word_end`, `find` and `till`, a `count` of 0 or
//! below, `word` and `word_end` from a line that draws nothing, and a
//! word that is drawn over two rows.
//!
//! * A missing `direction` is the error `block` and `heading` give for
//!   one.
//! * `value` for `find` and `till` is one character: missing, empty or
//!   longer it is invalid parameters, `view.bad_character`. A digit may
//!   come as a number, as a command string gives it (`value=1`).
//! * The parameters are checked before the column cursor is: with it
//!   off, a motion that lacks one answers that, not `view.no_column`.
//! * `count` is what it is for `block` and `heading`: 0 moves nothing, a
//!   negative count goes the other way.
//! * From a line that draws nothing `word` and `word_end` go on to the
//!   nearest line with text in their direction, as `char` does, and stop
//!   where their rule says from its edge.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// Lines (from 1): 1 `alpha beta` (the a's at 1, 5 and 10), 2 blank,
/// 3 `gamma. delta` (the full stop at 6, the d at 8), 4 blank, 5 `a1b 2`.
const TEXT: &str = "alpha beta\n\ngamma. delta\n\na1b 2\n";

fn text_view() -> (EventLoop, tempfile::TempDir) {
    selecting(TEXT, "edges.txt", 40, 12)
}

fn error(view: &mut EventLoop, params: Value) -> (Value, Value) {
    let error =
        dispatch(view, "view.goto", params.clone()).expect_err(&format!("{params} is an error"));
    (error["code"].clone(), error["data"]["kind"].clone())
}

#[test]
fn a_missing_direction_is_the_error_block_and_heading_give() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 3);
    let expected = error(&mut view, json!({"target": "block"}));
    assert_eq!(expected, (json!(-32602), json!("view.no_direction")));
    for params in [
        json!({"target": "char"}),
        json!({"target": "word"}),
        json!({"target": "word_end", "count": 2}),
        json!({"target": "find", "value": "a"}),
        json!({"target": "till", "value": "a"}),
    ] {
        assert_eq!(error(&mut view, params.clone()), expected, "{params}");
        assert_eq!(here(&mut view), (1, 3), "{params} moved nothing");
    }
}

#[test]
fn the_parameters_are_checked_before_the_column_cursor_is() {
    let (mut view, _tmp) = text_view();
    for target in ["char", "word", "word_end", "find", "till"] {
        assert_eq!(
            error(&mut view, json!({"target": target, "value": "a"})),
            (json!(-32602), json!("view.no_direction")),
            "{target} with the column off"
        );
    }
    for target in ["find", "till"] {
        assert_eq!(
            error(&mut view, json!({"target": target, "direction": "next"})),
            (json!(-32602), json!("view.bad_character")),
            "{target} with the column off"
        );
    }
}

#[test]
fn find_and_till_need_a_value_of_one_character() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    for target in ["find", "till"] {
        for value in [
            json!(null),
            json!(""),
            json!("ab"),
            json!("e\u{301}"),
            json!(10),
        ] {
            let mut params = json!({"target": target, "direction": "next"});
            if !value.is_null() {
                params["value"] = value;
            }
            assert_eq!(
                error(&mut view, params.clone()),
                (json!(-32602), json!("view.bad_character")),
                "{params}"
            );
            assert_eq!(here(&mut view), (1, 1), "{params} moved nothing");
        }
    }
}

#[test]
fn a_digit_to_find_may_come_as_a_number() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 5, 1);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "find", "value": 2, "direction": "next"}),
    );
    assert_eq!(here(&mut view), (5, 5));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "till", "value": 1, "direction": "prev"}),
    );
    assert_eq!(here(&mut view), (5, 3));
    assert_eq!(seek(&mut view, "find", "1", "prev", 1), (5, 2));
}

#[test]
fn a_line_and_a_percent_still_take_a_number_and_refuse_a_text() {
    let (mut view, _tmp) = text_view();
    for target in ["line", "percent"] {
        assert_eq!(
            error(&mut view, json!({"target": target, "value": "x"})),
            (json!(-32602), json!("view.bad_value")),
            "{target}"
        );
    }
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 5}),
    );
    assert_eq!(report(&mut view)["line"], 5);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": "x", "count": 3}),
    );
    assert_eq!(report(&mut view)["line"], 3, "a typed count replaces it");
    ok(
        &mut view,
        "view.goto",
        json!({"target": "percent", "value": 0}),
    );
    assert_eq!(report(&mut view)["line"], 1);
}

#[test]
fn a_count_of_zero_moves_nothing() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 3);
    for target in ["char", "word", "word_end"] {
        for dir in ["next", "prev"] {
            assert_eq!(go(&mut view, target, dir, 0), (1, 3), "{target} {dir}");
        }
    }
    for target in ["find", "till"] {
        assert_eq!(seek(&mut view, target, "a", "next", 0), (1, 3), "{target}");
        assert_eq!(seek(&mut view, target, "a", "prev", 0), (1, 3), "{target}");
    }
}

#[test]
fn a_negative_count_goes_the_other_way() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 3);
    assert_eq!(go(&mut view, "char", "next", -2), (1, 1));
    assert_eq!(go(&mut view, "char", "prev", -3), (1, 4));
    assert_eq!(go(&mut view, "word", "prev", -1), (1, 7));
    assert_eq!(go(&mut view, "word", "next", -1), (1, 1));
    assert_eq!(go(&mut view, "word_end", "prev", -2), (1, 10));
    assert_eq!(go(&mut view, "word_end", "next", -1), (1, 5));
    assert_eq!(seek(&mut view, "find", "a", "prev", -1), (1, 10));
    assert_eq!(seek(&mut view, "find", "a", "next", -2), (1, 1));
    assert_eq!(seek(&mut view, "till", "a", "prev", -2), (1, 9));
    assert_eq!(seek(&mut view, "till", "a", "next", -1), (1, 6));
}

fn on_the_blank(view: &mut EventLoop, line: usize) {
    column_on(view);
    ok(view, "view.cursor", json!({"line": line}));
    assert_eq!(here(view), (line, 1));
}

#[test]
fn from_a_line_that_draws_nothing_word_goes_to_the_nearest_word_in_its_direction() {
    let (mut view, _tmp) = text_view();
    on_the_blank(&mut view, 2);
    assert_eq!(next(&mut view, "word"), (3, 1));
    on_the_blank(&mut view, 2);
    assert_eq!(
        prev(&mut view, "word"),
        (1, 7),
        "the start of the word before"
    );
    on_the_blank(&mut view, 4);
    assert_eq!(prev(&mut view, "word"), (3, 8));
    on_the_blank(&mut view, 4);
    assert_eq!(go(&mut view, "word", "next", 2), (5, 5));
}

#[test]
fn from_a_line_that_draws_nothing_word_end_goes_to_the_nearest_end_in_its_direction() {
    let (mut view, _tmp) = text_view();
    on_the_blank(&mut view, 2);
    assert_eq!(
        next(&mut view, "word_end"),
        (3, 5),
        "the end of the word after"
    );
    on_the_blank(&mut view, 2);
    assert_eq!(prev(&mut view, "word_end"), (1, 10));
    on_the_blank(&mut view, 4);
    assert_eq!(prev(&mut view, "word_end"), (3, 12));
    on_the_blank(&mut view, 4);
    assert_eq!(
        go(&mut view, "word_end", "prev", 2),
        (3, 6),
        "the full stop"
    );
}

#[test]
fn a_word_drawn_over_two_rows_is_one_word_and_words_wrapped_at_a_space_are_two() {
    let (mut view, _tmp) = selecting(
        "ab xxxxxxxxxxxxxxxxxxxxxxxxx cd\n\naaaa bbbb cccc dddd eeee\n",
        "w.md",
        20,
        12,
    );
    let rows = screen(&mut view);
    assert_eq!(rows[1], "ab");
    assert_eq!(rows[2], "xxxxxxxxxxxxxxxxxxxx");
    assert_eq!(rows[3], "xxxxx cd");
    assert_eq!(rows[5], "aaaa bbbb cccc dddd");
    assert_eq!(rows[6], "eeee");
    place(&mut view, 1, 1);
    assert_eq!(next(&mut view, "word"), (1, 4));
    assert_eq!(next(&mut view, "word"), (1, 30), "not the row's first x");
    assert_eq!(prev(&mut view, "word_end"), (1, 28));
    assert_eq!(prev(&mut view, "word"), (1, 4));
    assert_eq!(next(&mut view, "word_end"), (1, 28));
    place(&mut view, 3, 16);
    assert_eq!(next(&mut view, "word_end"), (3, 19), "the last d");
    assert_eq!(next(&mut view, "word"), (3, 21));
    assert_eq!(prev(&mut view, "word_end"), (3, 19));
    place(&mut view, 3, 22);
    assert_eq!(prev(&mut view, "word"), (3, 21), "the row's first e");
}

/// A zero-width space is drawn in no cell: the place after it shows its
/// own character, which is what is found and what makes the word.
#[test]
fn a_place_after_a_zero_width_character_shows_its_own_character() {
    let (mut view, _tmp) = selecting("ab\u{200b}cd ef\n", "zero.md", 40, 8);
    assert_eq!(place(&mut view, 1, 1), (1, 1));
    assert_eq!(seek(&mut view, "find", "c", "next", 1), (1, 4));
    assert_eq!(place(&mut view, 1, 1), (1, 1));
    assert_eq!(next(&mut view, "word_end"), (1, 5), "abcd is one word");
    assert_eq!(next(&mut view, "word"), (1, 7));
}
