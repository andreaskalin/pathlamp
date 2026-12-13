//! `view.goto target=word|word_end` on the column cursor.
//!
//! A word, for these motions: a run of alphanumeric characters and `_`,
//! or a run of other characters that are not spaces (as in vi's `w`).
//! Spaces separate words and are none. `word` goes to the start of the
//! next or previous word over line ends; `word_end` to the last
//! character of the current or next word. A line that draws nothing
//! has no word and is not stopped at.
//!
//! Pinned where the story is silent (vi's behaviour): `word prev` from
//! inside a word is the start of that word; `word_end next` on a word's
//! last character is the end of the next word; `word_end prev` is the
//! end of the previous word; at the last word `word next` does nothing,
//! and so at the first `word prev`; a count beyond the words goes as
//! far as there are words.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;

/// Lines (from 1), with the columns of the words' starts:
/// 1 `alpha beta  gamma` (1, 7, 13); 2 `foo.bar, baz` (1 foo, 4 `.`,
/// 5 bar, 8 `,`, 10 baz); 3 blank; 4 `==> x_1 !?` (1, 5, 9);
/// 5 `日本 語x` (1, 4); 6 `end`.
const TEXT: &str = "alpha beta  gamma\nfoo.bar, baz\n\n==> x_1 !?\n日本 語x\nend\n";

fn text_view() -> (EventLoop, tempfile::TempDir) {
    selecting(TEXT, "words.txt", 40, 12)
}

const STARTS: [Pos; 14] = [
    (1, 1),
    (1, 7),
    (1, 13),
    (2, 1),
    (2, 4),
    (2, 5),
    (2, 8),
    (2, 10),
    (4, 1),
    (4, 5),
    (4, 9),
    (5, 1),
    (5, 4),
    (6, 1),
];

const ENDS: [Pos; 14] = [
    (1, 5),
    (1, 10),
    (1, 17),
    (2, 3),
    (2, 4),
    (2, 7),
    (2, 8),
    (2, 12),
    (4, 3),
    (4, 7),
    (4, 10),
    (5, 2),
    (5, 5),
    (6, 3),
];

#[test]
fn word_next_goes_from_start_to_start_over_punctuation_runs_wide_words_and_the_empty_line() {
    let (mut view, _tmp) = text_view();
    assert_eq!(place(&mut view, 1, 1), (1, 1));
    assert_eq!(walk(&mut view, "word", "next", 13), STARTS[1..]);
}

#[test]
fn word_next_at_the_last_word_does_nothing_and_is_no_error() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 6, 1);
    assert_eq!(next(&mut view, "word"), (6, 1));
    place(&mut view, 6, 3);
    assert_eq!(next(&mut view, "word"), (6, 3), "inside the last word too");
    place(&mut view, 5, 5);
    assert_eq!(next(&mut view, "word"), (6, 1));
}

#[test]
fn word_prev_goes_from_start_to_start_backwards() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 6, 1);
    let mut back: Vec<Pos> = STARTS[..13].to_vec();
    back.reverse();
    assert_eq!(walk(&mut view, "word", "prev", 13), back);
    assert_eq!(
        prev(&mut view, "word"),
        (1, 1),
        "at the first word nothing moves"
    );
}

#[test]
fn word_prev_from_inside_a_word_is_the_start_of_that_word() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 9);
    assert_eq!(prev(&mut view, "word"), (1, 7));
    place(&mut view, 2, 7);
    assert_eq!(prev(&mut view, "word"), (2, 5));
    place(&mut view, 4, 10);
    assert_eq!(prev(&mut view, "word"), (4, 9));
    place(&mut view, 5, 2);
    assert_eq!(prev(&mut view, "word"), (5, 1));
}

#[test]
fn from_a_space_word_goes_to_the_next_word_and_word_prev_to_the_one_before() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 6);
    assert_eq!(next(&mut view, "word"), (1, 7));
    place(&mut view, 1, 12);
    assert_eq!(next(&mut view, "word"), (1, 13), "the second of two spaces");
    place(&mut view, 1, 11);
    assert_eq!(prev(&mut view, "word"), (1, 7));
    place(&mut view, 1, 6);
    assert_eq!(prev(&mut view, "word"), (1, 1));
}

#[test]
fn word_crosses_line_ends_in_both_directions() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 13);
    assert_eq!(next(&mut view, "word"), (2, 1));
    assert_eq!(prev(&mut view, "word"), (1, 13));
    place(&mut view, 2, 10);
    assert_eq!(
        next(&mut view, "word"),
        (4, 1),
        "the empty line 3 is not stopped at"
    );
    assert_eq!(prev(&mut view, "word"), (2, 10));
    place(&mut view, 4, 1);
    assert_eq!(prev(&mut view, "word"), (2, 10));
}

#[test]
fn word_with_a_count_goes_that_many_words() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(go(&mut view, "word", "next", 3), (2, 1));
    assert_eq!(go(&mut view, "word", "next", 5), (4, 1));
    assert_eq!(go(&mut view, "word", "prev", 2), (2, 8));
    assert_eq!(
        go(&mut view, "word", "next", 100),
        (6, 1),
        "as far as there are words"
    );
    assert_eq!(go(&mut view, "word", "prev", 100), (1, 1));
}

#[test]
fn word_end_next_goes_from_end_to_end_and_from_an_end_to_the_next_word_s_end() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(walk(&mut view, "word_end", "next", 14), ENDS);
    assert_eq!(
        next(&mut view, "word_end"),
        (6, 3),
        "at the last word's end nothing moves"
    );
}

#[test]
fn word_end_next_from_inside_a_word_is_the_end_of_that_word() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 3);
    assert_eq!(next(&mut view, "word_end"), (1, 5));
    place(&mut view, 2, 5);
    assert_eq!(next(&mut view, "word_end"), (2, 7));
    place(&mut view, 5, 1);
    assert_eq!(next(&mut view, "word_end"), (5, 2));
}

#[test]
fn word_end_next_from_a_space_is_the_end_of_the_next_word() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 6);
    assert_eq!(next(&mut view, "word_end"), (1, 10));
    place(&mut view, 1, 11);
    assert_eq!(next(&mut view, "word_end"), (1, 17));
}

#[test]
fn word_end_prev_is_the_end_of_the_previous_word() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 6, 3);
    let mut back: Vec<Pos> = ENDS[..13].to_vec();
    back.reverse();
    assert_eq!(walk(&mut view, "word_end", "prev", 13), back);
    assert_eq!(
        prev(&mut view, "word_end"),
        (1, 5),
        "at the first word nothing moves"
    );
    place(&mut view, 1, 8);
    assert_eq!(
        prev(&mut view, "word_end"),
        (1, 5),
        "from inside a word, the word before"
    );
    place(&mut view, 1, 10);
    assert_eq!(prev(&mut view, "word_end"), (1, 5));
    place(&mut view, 1, 1);
    assert_eq!(
        prev(&mut view, "word_end"),
        (1, 1),
        "no word before the first"
    );
}

#[test]
fn word_end_with_a_count_and_beyond_the_words() {
    let (mut view, _tmp) = text_view();
    place(&mut view, 1, 1);
    assert_eq!(go(&mut view, "word_end", "next", 3), (1, 17));
    assert_eq!(go(&mut view, "word_end", "prev", 2), (1, 5));
    assert_eq!(go(&mut view, "word_end", "next", 100), (6, 3));
    assert_eq!(go(&mut view, "word_end", "prev", 100), (1, 5));
}

#[test]
fn the_words_of_what_is_drawn_not_of_the_markup_around_them() {
    let (mut view, _tmp) = selecting(
        "see **bold** end\n\n日本 é\n\ne\u{301}x y\n\n- item one\n\n# Head\n",
        "doc.md",
        40,
        20,
    );
    place(&mut view, 1, 1);
    assert_eq!(next(&mut view, "word"), (1, 7), "the b, not the stars");
    assert_eq!(next(&mut view, "word"), (1, 14));
    assert_eq!(next(&mut view, "word"), (3, 1));
    assert_eq!(next(&mut view, "word"), (3, 4));
    assert_eq!(next(&mut view, "word"), (5, 1));
    assert_eq!(next(&mut view, "word"), (5, 5));
    assert_eq!(next(&mut view, "word"), (7, 3), "the marker is not a word");
    assert_eq!(next(&mut view, "word"), (7, 8));
    assert_eq!(next(&mut view, "word"), (9, 3), "the hash is not a word");
    assert_eq!(prev(&mut view, "word"), (7, 8));
    place(&mut view, 1, 1);
    assert_eq!(next(&mut view, "word_end"), (1, 3));
    assert_eq!(next(&mut view, "word_end"), (1, 10), "the d, not the stars");
    assert_eq!(next(&mut view, "word_end"), (1, 16));
    place(&mut view, 5, 1);
    assert_eq!(
        next(&mut view, "word_end"),
        (5, 3),
        "e, the accent and x are one word"
    );
    assert_eq!(highlight(&view, 40, 20), vec![(2, 6)]);
}

#[test]
fn word_in_a_table_and_a_code_block_stays_on_the_text() {
    let doc = "```\nab cd\n```\n\n| a | b c |\n|---|---|\n| 日 | d |\n";
    let (mut view, _tmp) = selecting(doc, "doc.md", 40, 16);
    place(&mut view, 2, 1);
    assert_eq!(next(&mut view, "word"), (2, 4));
    assert_eq!(next(&mut view, "word"), (5, 3), "over the closing fence");
    assert_eq!(next(&mut view, "word"), (5, 7));
    assert_eq!(next(&mut view, "word"), (5, 9));
    assert_eq!(next(&mut view, "word"), (7, 3), "over the rule");
    assert_eq!(next(&mut view, "word"), (7, 7));
    assert_eq!(prev(&mut view, "word_end"), (7, 3));
    assert_eq!(prev(&mut view, "word"), (5, 9));
}

#[test]
fn word_in_a_numbered_code_block_is_not_stopped_by_the_gutter() {
    let (mut view, _tmp) = selecting("```\nab cd\nef\n```\n", "doc.md", 40, 12);
    toggle(&mut view, "view.code_line_numbers");
    assert!(screen(&mut view)[2].starts_with("│ 1 ab cd"));
    place(&mut view, 2, 1);
    assert_eq!(next(&mut view, "word"), (2, 4));
    assert_eq!(next(&mut view, "word"), (3, 1));
    assert_eq!(highlight(&view, 40, 12), vec![(5, 4)]);
    assert_eq!(prev(&mut view, "word_end"), (2, 5));
}
