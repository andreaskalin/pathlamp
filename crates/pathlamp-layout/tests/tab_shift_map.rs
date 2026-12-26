//! Position map on lines with inline markup after a tab that is a nested
//! list item's indent: a cell's offset maps back to a cell on its own line,
//! at or before it, and all cells in between show the same offset. A text
//! longer than its source range, or a span shifted off its bytes, breaks
//! this.

mod common;

use common::{doc, width};
use pathlamp_layout::{Cell, Glyphs, LayoutOptions, layout};

fn cell(line: usize, col: usize) -> Cell {
    Cell { line, col }
}

fn assert_first_cell_on_the_same_line(md: &str, width_: usize) {
    let d = doc(md);
    let l = layout(&d, width_, &LayoutOptions::default(), Glyphs::Unicode);
    for (i, line) in l.lines.iter().enumerate() {
        for col in 0..width(line) {
            let at = cell(i, col);
            let Some(o) = l.map.to_source(at) else {
                continue;
            };
            let first = l.map.to_cell(o).expect("a mapped offset maps back");
            assert!(
                first.line == i && first.col <= col,
                "{md:?} at width {width_}: cell {at:?} -> offset {o}, \
                 whose first cell is {first:?} (line {i})"
            );
            for c in first.col..=col {
                assert_eq!(
                    l.map.to_source(cell(i, c)),
                    Some(o),
                    "{md:?} at width {width_}: cell {at:?} -> {o}, first {first:?}, \
                     but cell {c} differs"
                );
            }
        }
    }
}

fn at_widths(md: &str) {
    for w in [1, 2, 3, 5, 80] {
        assert_first_cell_on_the_same_line(md, w);
    }
}

// The last text follows the markup: comrak 0.55 had its range one byte late
// and past the end of the line, so the text was longer than its range.
#[test]
fn story_example_two_maps_on_its_own_line() {
    at_widths(" * * é\n\tz*z*z*");
}

#[test]
fn a_last_text_after_emphasis_maps_on_its_own_line() {
    at_widths(" * * é\n\ta*b*c*");
}

#[test]
fn a_last_text_after_strong_emphasis_maps_on_its_own_line() {
    at_widths(" * * é\n\tz **s**s**");
}

#[test]
fn a_last_text_after_inline_code_maps_on_its_own_line() {
    at_widths(" * * é\n\tz `c`c`");
}

#[test]
fn a_last_text_after_emphasis_in_an_ordered_inner_list_maps_on_its_own_line() {
    at_widths("1. a\n   1. é\n\tz*z*z*");
}

#[test]
fn a_two_column_shift_and_a_last_text_map_on_their_own_line() {
    at_widths("- é\n  1. b\n\tz*z*z*");
}

#[test]
fn two_tab_lines_with_a_last_text_map_on_their_own_lines() {
    at_widths(" * * é\n\tz*z*z*\n\tw*w*w*");
}

#[test]
fn a_text_after_two_emphases_maps_on_its_own_line() {
    at_widths(" * * é\n\tz*z*z* z*");
}
