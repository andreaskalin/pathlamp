//! How wide the picture of a formula within a line is (markdown 6,
//! inline-formulas): the cells that hold its ink, and none for the space that
//! a letter has beside it, which would be a gap in the text.

#![cfg(feature = "pictures")]

mod bitmap_common;
mod formula_common;

use bitmap_common::{em, pixels_in_line, set, set_in_line, stands};
use formula_common::draw_as;

const CELLS: [(u16, u16); 7] = [
    (8, 16),
    (9, 17),
    (9, 18),
    (10, 20),
    (11, 23),
    (12, 26),
    (20, 40),
];

/// The letters and signs that a text has alone, and some more.
fn formulas() -> impl Iterator<Item = String> {
    let letters = ('a'..='z').chain('A'..='Z').chain('0'..='9');
    let more = [
        r"\alpha",
        r"\lambda",
        r"\mu",
        r"\pi",
        r"\theta",
        r"\Omega",
        r"\mathbb{R}",
        r"\infty",
        r"\in",
        "x_1",
        "x_j",
        "y^2",
        r"\bar{x}",
        "f(x)",
        "n+1",
        r"\sum_i a_i",
    ];
    letters
        .map(String::from)
        .chain(more.into_iter().map(String::from))
}

/// The width in em of the ink of `tex` within a line.
fn ink(tex: &str) -> f64 {
    let ink = draw_as(tex, false).ink().expect("it has ink");
    ink.right - ink.left
}

#[test]
fn a_formula_in_a_line_has_no_cell_more_than_its_ink_needs() {
    for cell in CELLS {
        for tex in formulas() {
            let em = em(cell.1) * stands(&set_in_line(&tex), cell.1).scale;
            let fewest = |off: f64| ((ink(&tex) * em + off) / f64::from(cell.0)).ceil();
            let cells = (pixels_in_line(&tex, cell).width / usize::from(cell.0)) as f64;
            assert!(
                (fewest(-0.1)..=fewest(0.1)).contains(&cells),
                "{cells} cells for {} pixels: {tex} in {cell:?}",
                ink(&tex) * em
            );
        }
    }
}

/// The one a reader saw: nine pixels to a cell, and an `x` that is given a
/// little more and has a little less of ink. In some cells, as those of 12 by
/// 26, its ink is wider than one.
#[test]
fn an_x_in_a_line_is_one_cell_where_its_ink_is_no_wider() {
    for cell in [(8, 16), (9, 17), (9, 18), (10, 20), (20, 40)] {
        let em = em(cell.1);
        assert!(ink("x") * em <= f64::from(cell.0), "the premise: {cell:?}");
        assert!(set_in_line("x").width * em > f64::from(cell.0), "{cell:?}");
        let found = pixels_in_line("x", cell);
        assert_eq!(found.width, usize::from(cell.0), "{cell:?}");
    }
}

/// A space at an end is no ink either; one between two letters is kept.
#[test]
fn only_the_space_at_the_ends_of_a_formula_goes() {
    let cell = (9, 17);
    let width = |tex: &str| pixels_in_line(tex, cell).width;
    assert_eq!(width(r"\quad x \quad"), width("x"));
    assert!(width(r"x \quad x") > width("x x") + 9);
}

/// A block has the room that the font gives a letter.
#[test]
fn a_formula_in_a_room_is_as_wide_as_it_was() {
    let shape = draw_as("x", true).ink().unwrap();
    assert!(set("x").width > shape.right - shape.left + 0.01);
    let spaced = set(r"x \quad").width - set("x").width;
    assert!((spaced - 1.0).abs() < 0.01, "{spaced}");
}
