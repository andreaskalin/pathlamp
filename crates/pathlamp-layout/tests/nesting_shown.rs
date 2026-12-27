//! The text behind more container marks than the parser takes as marks (the
//! rule is in `crates/pathlamp-markdown/tests/nesting_limit.rs`) is drawn,
//! and what is laid out is in proportion to it: were the containers as wide
//! as the window, every character would be on a line of its own behind all of
//! their bars, and a line of 300 kB of `>` take gigabytes.

mod common;

use common::{doc, text};
use pathlamp_layout::{Glyphs, LayoutOptions, layout};

/// The marks of a line that open or go on with a block.
const MARKS: usize = 16;

/// `unit` over and over with `each` marks in it, `>` or `+`, then a word.
#[track_caller]
fn assert_drawn(unit: &str, each: usize) {
    let times = 20_000 / unit.len();
    let md = format!("{}word\n\nafter\n", unit.repeat(times));
    for width in [120, 80, 40, 30, 20] {
        let options = LayoutOptions::default();
        let laid = layout(&doc(&md), width, &options, Glyphs::Unicode);
        let what = format!("{unit:?} {times} times at {width}");
        // Joined without the bars, so that a word cut where a line wraps is
        // still found.
        let shown: String = laid
            .lines
            .iter()
            .map(|line| {
                text(line)
                    .trim_start_matches([' ', '│', '•', '◦', '▪'])
                    .to_string()
            })
            .collect();
        assert!(shown.contains("word"), "{what}: no word");
        assert!(shown.contains("after"), "{what}: nothing after it");
        // The marks that open nothing are text.
        let marks = shown.matches(['>', '+']).count();
        assert_eq!(marks, times * each - MARKS, "{what}: the marks drawn");
        let runs: usize = laid.lines.iter().map(|line| line.runs.len()).sum();
        assert!(runs <= 8 * md.len(), "{what}: {runs} runs");
    }
}

#[test]
fn the_text_behind_very_many_quote_marks_is_drawn() {
    assert_drawn(">", 1);
    assert_drawn("> ", 1);
}

#[test]
fn the_text_behind_very_many_list_marks_is_drawn() {
    assert_drawn("+ ", 1);
    assert_drawn("> + ", 2);
}
