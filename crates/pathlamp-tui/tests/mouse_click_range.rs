//! `pathlamp_tui::mouse::click_range`: the source range the second and
//! third click of a multi-click select, as a pure function of the view
//! and the cell. Cells are 1-based, as the terminal counts.
//!
//! A word is a run of alphanumeric characters and `_`; on anything else
//! the second click selects that one character. The third click selects
//! the row as drawn (P48): what the row shows, which is the whole
//! source line when the row is all of it, without the line end. A cell
//! that shows nothing of the source has no range, and nor has any other
//! count.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::mouse::{click_range, source_offset};
use pathlamp_tui::{EventLoop, Size, Viewing};
use proptest::prelude::*;

fn viewer(text: &str, name: &str, width: u16, height: u16) -> (EventLoop, tempfile::TempDir) {
    viewing_file(name, text, Size { width, height }, true)
}

fn range(view: &mut EventLoop, at: (u16, u16), count: u8) -> Option<(usize, usize)> {
    click_range(view.view_mut(), at, count).map(|range| (range.start, range.end))
}

#[test]
fn the_second_click_selects_the_word_the_third_the_line_and_no_other_count_anything() {
    let text = "foo_bar, baz\nnext\n";
    let (mut view, _tmp) = viewer(text, "doc.txt", 40, 12);
    let at = cell_of(&mut view, "bar", 1);

    assert_eq!(range(&mut view, at, 1), None);
    assert_eq!(range(&mut view, at, 2), Some((0, 7)));
    assert_eq!(range(&mut view, at, 3), Some((0, 12)));
    assert_eq!(range(&mut view, at, 4), None);
}

#[test]
fn the_third_click_selects_the_row_of_a_paragraph_drawn_on_several() {
    let text = "aaaa bbbb cccc\ndddd eeee ffff gggg\nhhhh iiii\n";
    let (mut view, _tmp) = viewer(text, "para.md", 20, 12);
    assert_eq!(screen(&mut view)[2], "eeee ffff gggg hhhh");
    let at = |needle: &str| text.find(needle).unwrap();

    let first = cell_of(&mut view, "cccc", 0);
    assert_eq!(range(&mut view, first, 3), Some((0, at("dddd") + 4)));
    let second = cell_of(&mut view, "hhhh", 0);
    assert_eq!(
        range(&mut view, second, 3),
        Some((at("eeee"), at("hhhh") + 4))
    );
    let third = cell_of(&mut view, "iiii", 0);
    assert_eq!(
        range(&mut view, third, 3),
        Some((at("iiii"), at("iiii") + 4)),
        "to the end of the source line, without its end"
    );
    // The word is the word, whatever row it is on.
    assert_eq!(
        range(&mut view, second, 2),
        Some((at("hhhh"), at("hhhh") + 4))
    );
}

#[test]
fn punctuation_and_a_space_are_a_word_of_one_character() {
    let text = "foo, bar\n";
    let (mut view, _tmp) = viewer(text, "doc.txt", 40, 12);
    let comma = cell_of(&mut view, ",", 0);
    let space = (comma.0 + 1, comma.1);

    assert_eq!(range(&mut view, comma, 2), Some((3, 4)));
    assert_eq!(range(&mut view, space, 2), Some((4, 5)));
}

#[test]
fn a_letter_with_a_combining_mark_is_not_cut_from_it() {
    let text = "e\u{301}x yz\n";
    let (mut view, _tmp) = viewer(text, "doc.txt", 40, 12);
    let at = cell_of(&mut view, "e\u{301}x", 0);

    assert_eq!(range(&mut view, at, 2), Some((0, 4)));
}

#[test]
fn an_empty_line_has_no_triple_click_range() {
    let text = "a\n\nb\n";
    let (mut view, _tmp) = viewer(text, "doc.txt", 40, 12);

    assert_eq!(range(&mut view, (5, 3), 3), None);
}

#[test]
fn a_cell_that_shows_nothing_of_the_source_has_no_range() {
    let text = "alpha\n";
    let (mut view, _tmp) = viewer(text, "doc.txt", 40, 12);

    assert_eq!(range(&mut view, (30, 2), 2), None);
    assert_eq!(range(&mut view, (3, 9), 3), None);
    assert_eq!(range(&mut view, (3, 1), 2), None);
}

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "alpha",
        "beta",
        "é",
        "日本",
        "e\u{301}x",
        "x",
        "gamma_1",
        ",",
        "-",
        "(z9)",
        "..",
        "日",
    ])
}

fn line() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 0..8).prop_map(|w| w.join(" "))
}

fn document() -> impl Strategy<Value = String> {
    prop::collection::vec(line(), 1..8).prop_map(|lines| lines.join("\n") + "\n")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_double_click_selects_a_substring_with_the_character_under_the_cell_and_no_line_end_and_a_triple_click_one_line(
        doc in document(),
        width in prop::sample::select(vec![8u16, 13, 24, 40]),
        numbers in any::<bool>(),
        pick in 0usize..10_000,
    ) {
        let height = 16;
        let (mut view, _tmp) = viewer(&doc, "doc.txt", width, height);
        if numbers {
            ok(&mut view, "config.toggle", serde_json::json!({"name": "view.line_numbers"}));
        }
        let mut mapped = Vec::new();
        for row in 1..=height {
            for col in 1..=width {
                if let Some(offset) = source_offset(view.view_mut(), col, row) {
                    mapped.push(((col, row), offset));
                }
            }
        }
        prop_assume!(!mapped.is_empty());
        let (cell, offset) = mapped[pick % mapped.len()];

        let (start, end) = range(&mut view, cell, 2).expect("a word");
        let word = &doc[start..end];
        prop_assert!(start <= offset && offset < end, "{offset} not in {start}..{end} of {doc:?}");
        prop_assert!(!word.contains(['\n', '\r']), "{word:?}");

        let lines: Vec<(usize, &str)> = doc
            .split('\n')
            .scan(0, |at, text| { let start = *at; *at += text.len() + 1; Some((start, text)) })
            .collect();
        match range(&mut view, cell, 3) {
            Some((start, end)) => {
                // The row clicked (P48): a line, or the piece of a line
                // a wrapped row shows (release 2, wrap-long-lines).
                prop_assert!(
                    lines.iter().any(|&(at, text)| at <= start && end <= at + text.len()),
                    "{start}..{end} is no row of {doc:?}"
                );
                prop_assert!(start <= offset && offset < end);
            }
            None => {
                let line = lines.iter().find(|&&(at, text)| at <= offset && offset <= at + text.len());
                prop_assert!(line.is_some_and(|&(_, text)| text.is_empty()));
            }
        }
    }
}
