//! A reload keeps the cursor on its character when lines above it go away
//! and that takes the character above the top of the screen
//! (reload-character-above-top, release 2).
//!
//! In Markdown the lines of a paragraph are joined, so with lines of it
//! gone, `zeta`, on the second row of its source line, is on the first.

mod above_top_common;
mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;

use above_top_common::*;
use proptest::prelude::*;

/// The story's case: the three lines above the cursor's line are removed.
#[test]
fn the_cursor_stays_on_zeta_when_three_lines_above_are_removed() {
    zeta("a.md", &[], false);
}

/// The paragraph keeps a line before the removed ones.
#[test]
fn the_cursor_stays_on_zeta_when_lines_inside_its_paragraph_are_removed() {
    zeta("a.md", &["head"], false);
}

#[test]
fn the_cursor_stays_on_zeta_with_a_selection_begun() {
    zeta("a.md", &[], true);
}

#[test]
fn the_cursor_stays_on_zeta_with_a_selection_inside_its_paragraph() {
    zeta("a.md", &["head"], true);
}

/// Words, a line of them.
fn words(count: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    let word = prop::sample::select(vec![
        "a", "io", "eta", "beta", "gamma", "theta", "epsilon", "lambdamu",
    ]);
    prop::collection::vec(word, count).prop_map(|words| words.join(" "))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever is removed above the cursor's line in its paragraph, the
    /// cursor is on its character after the reload, and on the screen.
    #[test]
    fn the_cursor_stays_on_its_character(
        keep in prop::collection::vec(words(1..6), 0..3),
        gone in prop::collection::vec(words(1..6), 1..5),
        line in words(5..12),
        word: prop::sample::Index,
        width in 20u16..36,
        height in 6u16..10,
        selection: bool,
    ) {
        // The first character of a word.
        let starts: Vec<usize> = std::iter::once(0)
            .chain(line.match_indices(' ').map(|(at, _)| at + 1))
            .collect();
        let col = starts[word.index(starts.len())] + 1;
        let keep: Vec<&str> = keep.iter().map(String::as_str).collect();
        let gone: Vec<&str> = gone.iter().map(String::as_str).collect();
        let (wanted, got) = run(&Case {
            name: "a.md",
            size: (width, height),
            keep: &keep,
            gone: &gone,
            line: &line,
            col,
            selection,
        });
        prop_assert_eq!(got, wanted, "(line, column, on the screen)");
    }
}
