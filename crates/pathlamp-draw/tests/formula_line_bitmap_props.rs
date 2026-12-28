//! Of any ordinary formula within a line there is a picture or a reason
//! (markdown 6, inline-formulas): the picture is one row high and never of
//! letters under 0.7 of their size, and the reason is right.

#![cfg(feature = "pictures")]

mod bitmap_common;
mod formula_common;

use bitmap_common::{INK, look, png_pixels, size_in};
use formula_common::painted;
use pathlamp_draw::{MAX_BITMAP_SIDE, NotDrawn, formula_line_bitmap, formula_svg};
use proptest::prelude::*;

const PARTS: [&str; 24] = [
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
            prop_oneof![6 => 0..20usize, 1 => 20..PARTS.len()], 1..7),
        cell in (5u16..=40, 9u16..=80),
    ) {
        let tex = parts.iter().map(|n| PARTS[*n]).collect::<Vec<_>>().join(" ");
        let set = formula_svg(&tex, false).unwrap();
        let em = (0.94 * f64::from(cell.1)).clamp(8.0, 64.0);
        let above = (0.77 * f64::from(cell.1)).round();
        let below = f64::from(cell.1) - above;
        // Every one of these has something above its baseline.
        let mut fits = above / ((set.height - set.depth) * em);
        if set.depth > 0.0 {
            fits = fits.min(below / (set.depth * em));
        }
        match formula_line_bitmap(&set, look(cell, INK)) {
            Ok(made) => {
                let size = size_in(&made, cell);
                prop_assert_eq!(made.rows, 1);
                prop_assert!(size.0 <= MAX_BITMAP_SIDE as usize);
                prop_assert!(fits > 0.69, "{} of its size: {}", fits, tex);
                let pixels = png_pixels::read(&made.png).unwrap();
                let ink = pixels.extent(|[.., opaque]| opaque > 0).expect("it has ink");
                let shape = painted(&set).unwrap().ink().unwrap();
                let whole = (shape.bottom - shape.top) * em;
                let found = ink.height() as f64;
                prop_assert!(found >= 0.69 * whole - 1.0, "{} of {}: {}", found, whole, tex);
                // An edge that is in a pixel makes it one more, at each side.
                let right = fits.min(1.0) * whole;
                let within = right * 0.985 - 1.0..=right * 1.015 + 2.0;
                prop_assert!(within.contains(&found), "{}, not {:?}: {}", found, within, tex);
            }
            Err(why) => {
                prop_assert_eq!(why, NotDrawn::TooTall, "{}", tex);
                prop_assert!(fits < 0.71, "it would be {} of its size: {}", fits, tex);
            }
        }
    }
}
