//! The size of a formula holds all that it paints (markdown 6, formula-svg):
//! a picture of that size cuts nothing off.
//!
//! The ink is measured on the outlines (`test-support/svg.rs`), at points that
//! are all on it. So what is past the size here is truly cut off, by at least
//! as much; and a size that is much larger than the ink is seen as well, by
//! the formulas that have no room round them.

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::{draw_as, svg::ROUNDING};

/// Ends that pass the box a letter or a line is set in, on every side.
const PAST_THEIR_BOX: [&str; 22] = [
    r"\boldsymbol{f}",
    r"\bm{f}",
    r"x\mathbfit{f}",
    "f",
    "j",
    r"\rho",
    r"\mathit{f}",
    r"\mathcal{Y}",
    r"\cancel{x}",
    r"\bcancel{abc}",
    r"\xcancel{f}",
    r"\cancel{\frac{a}{b}}",
    r"\textcircled{a}",
    r"\boxed{f}",
    r"\mathllap{abc}",
    r"\mathrlap{abc}",
    r"\mathrlap{\cancel{abc}}x",
    r"\smash{\frac{a}{b}}",
    r"\rotatebox{45}{fff}",
    r"\rotatebox{200}{f}",
    r"\reflectbox{f}",
    r"\scalebox{-2}{f}",
];

const ORDINARY: [&str; 6] = [
    r"\frac{a+b}{c}",
    r"\sqrt[3]{\frac{x}{y}}",
    r"\begin{bmatrix}a&b\\c&d\\e&f\end{bmatrix}",
    r"\sum_{i=1}^{n} f_i",
    r"\ce{A <=>[f] B^2+}",
    r"\underbrace{a+b}_{f}",
];

#[test]
fn no_ink_is_past_the_size() {
    for tex in PAST_THEIR_BOX.into_iter().chain(ORDINARY) {
        for block in [true, false] {
            let drawn = draw_as(tex, block);
            let past = drawn.outside();
            assert!(past < ROUNDING, "{past} em past {:?}: {tex}", drawn.view);
        }
    }
}

#[test]
fn a_letter_alone_has_no_more_room_than_its_own() {
    for tex in ["x", "f", r"\bm{f}", r"\cancel{x}", r"\boxed{f}", r"\rho"] {
        let drawn = draw_as(tex, true);
        let (ink, view) = (drawn.ink().unwrap(), drawn.view);
        for (room, side) in [
            (ink.left - view.left, "left"),
            (ink.top - view.top, "top"),
            (view.right - ink.right, "right"),
            (view.bottom - ink.bottom.max(0.0), "bottom"),
        ] {
            assert!(room < 0.15, "{room} em free at the {side}: {tex}");
        }
    }
}

/// A line beside the formula stands on its baseline: the depth is what is
/// below that, whatever is in the formula.
#[test]
fn the_depth_is_measured_from_the_baseline() {
    for tex in PAST_THEIR_BOX.into_iter().chain(ORDINARY) {
        let drawn = draw_as(&format!(r"{{{tex}}}\rule{{1em}}{{2em}}"), true);
        let rule = drawn.shapes.last().unwrap().bounds();
        let off = rule.bottom.abs().max((rule.top + 2.0).abs());
        assert!(off < ROUNDING, "{rule:?} does not stand on 0: {tex}");
    }
}
