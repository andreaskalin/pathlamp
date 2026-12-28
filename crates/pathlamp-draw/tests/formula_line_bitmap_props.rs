//! Of any ordinary formula within a line there is a picture or a reason
//! (markdown 6, inline-formulas): the picture is one row high, never of letters
//! under 0.7 of their size, and raised by no more than it must, and the reason
//! is right.

#![cfg(feature = "pictures")]

mod bitmap_common;
mod formula_common;

use bitmap_common::{INK, Stands, baseline, em, look, png_pixels, size_in, stands};
use formula_common::painted;
use pathlamp_draw::{MAX_BITMAP_SIDE, NotDrawn, formula_line_bitmap, formula_svg};
use proptest::prelude::*;

const PARTS: [&str; 26] = [
    "x",
    "f",
    "g",
    "Q",
    "12",
    r"\alpha",
    r"\in",
    "+",
    "=",
    "(",
    ")",
    "x_1",
    "x_j",
    r"\log_2",
    "y^2",
    "x_i^2",
    r"x_{n_1}",
    r"\bar{x}",
    r"\hat{A}",
    r"\sqrt{x}",
    r"\sum_i",
    r"\int_0^1",
    r"\mathbb{R}",
    r"\text{if }",
    r"\frac{a}{b}",
    r"\binom{n}{k}",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn an_ordinary_formula_is_a_row_that_can_be_read_or_there_is_a_reason(
        // Letters and signs come more often than what is too tall.
        parts in prop::collection::vec(
            prop_oneof![6 => 0..22usize, 1 => 22..PARTS.len()], 1..7),
        cell in (5u16..=40, 9u16..=80),
    ) {
        let tex = parts.iter().map(|n| PARTS[*n]).collect::<Vec<_>>().join(" ");
        let set = formula_svg(&tex, false).unwrap();
        let em = em(cell.1);
        let Stands { raised, scale } = stands(&set, cell.1);
        match formula_line_bitmap(&set, look(cell, INK)) {
            Ok(made) => {
                let size = size_in(&made, cell);
                prop_assert_eq!(made.rows, 1);
                prop_assert!(size.0 <= MAX_BITMAP_SIDE as usize);
                prop_assert!(scale > 0.69, "{} of its size: {}", scale, tex);
                let pixels = png_pixels::read(&made.png).unwrap();
                let ink = pixels.extent(|[.., opaque]| opaque > 0).expect("it has ink");
                let shape = painted(&set).unwrap().ink().unwrap();
                let whole = (shape.bottom - shape.top) * em;
                let found = ink.height() as f64;
                prop_assert!(found >= 0.69 * whole - 1.0, "{} of {}: {}", found, whole, tex);
                // An edge that is in a pixel makes it one more, at each side.
                let right = scale * whole;
                let within = right * 0.985 - 1.0..=right * 1.015 + 2.0;
                prop_assert!(within.contains(&found), "{}, not {:?}: {}", found, within, tex);
                // Its baseline is where the row's ink says it is.
                let ink = pixels.ink().expect("it has ink");
                let part = -shape.top / (shape.bottom - shape.top);
                let found = ink.top as f64 + ink.height() as f64 * part;
                let right = (baseline(cell.1) - raised) as f64;
                prop_assert!((found - right).abs() <= 1.25, "{}, not {}: {}", found, right, tex);
            }
            Err(why) => {
                prop_assert_eq!(why, NotDrawn::TooTall, "{}", tex);
                prop_assert!(scale < 0.71, "it would be {} of its size: {}", scale, tex);
            }
        }
    }
}
