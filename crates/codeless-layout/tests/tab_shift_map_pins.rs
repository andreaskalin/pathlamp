//! Guards for lines after a tab indent in a nested list that already map
//! right: the shapes where the shifted range stays inside the line.

mod common;

use codeless_layout::{Cell, Glyphs, LayoutOptions, layout};
use common::{doc, width};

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

#[test]
fn story_example_one_maps_on_its_own_line() {
    at_widths(" * * é\n\tz *z* z");
}

#[test]
fn a_link_after_the_tab_maps_on_its_own_line() {
    at_widths(" * * é\n\tz [l](u) z");
}

#[test]
fn inline_code_after_the_tab_maps_on_its_own_line() {
    at_widths(" * * é\n\tz `c` z");
}

#[test]
fn strong_emphasis_after_the_tab_maps_on_its_own_line() {
    at_widths(" * * é\n\tz **s** z");
}

#[test]
fn an_image_after_the_tab_maps_on_its_own_line() {
    at_widths(" * * é\n\tz ![i](u) z");
}

#[test]
fn emphasis_at_the_start_of_the_tab_line_maps_on_its_own_line() {
    at_widths(" * * é\n\t*z* z");
}

#[test]
fn a_two_column_shift_maps_on_its_own_line() {
    at_widths("- é\n  1. b\n\tz *z* z");
}

#[test]
fn two_tab_lines_map_on_their_own_lines() {
    at_widths(" * * é\n\tz *z* z\n\tw *w* w");
}
