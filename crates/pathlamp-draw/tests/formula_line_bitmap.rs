//! The bitmap of a formula within a line of text (markdown 6,
//! inline-formulas): one row, on the baseline of the text round it or a little
//! above that, as large as in a block or a little smaller, and none where it
//! would be too small to read.
//!
//! Where the baseline is, and how large a formula is, is measured in the
//! pixels, against the outlines the formula has (`test-support/svg.rs`).

#![cfg(feature = "pictures")]

mod bitmap_common;
mod formula_common;

use bitmap_common::{
    INK, Stands, WIDE, baseline, covered, em, look, made_in_line, most_raised, pixels,
    pixels_in_line, png_pixels, scale_at, set_in_line, stands,
};
use formula_common::{draw_as, svg::Bounds};
use pathlamp_draw::{FormulaSvg, Ink, NotDrawn, formula_line_bitmap, formula_svg};

/// From the smallest letters to the largest.
const CELLS: [(u16, u16); 9] = [
    (5, 9),
    (7, 15),
    (9, 17),
    (9, 18),
    (10, 20),
    (12, 26),
    (17, 34),
    (20, 40),
    (40, 80),
];

/// Of an ordinary terminal.
const ORDINARY: [(u16, u16); 4] = [(9, 17), (10, 20), (12, 26), (20, 40)];

/// Those that the story names, with letters that go below the line and marks
/// above them.
const LETTERS: [&str; 6] = ["x", "x_1", "y^2", r"\bar{x}", "g", r"\sqrt{x}"];

/// More that fit a row, some that reach past the box they are set in.
const MORE: [&str; 14] = [
    "E = mc^2",
    "f(x)",
    r"\alpha_{i}",
    r"\hat f",
    "a/b",
    "f",
    "j",
    r"\boldsymbol{f}",
    r"\mathcal{Y}",
    r"\overline{x}",
    r"\mathllap{abc}",
    r"\mathrlap{abc}",
    r"\text{fgj}",
    r"|x| \le \{y\}",
];

/// Common ones that reach so far below the line that they are raised.
const RAISED: [&str; 8] = [
    "x_j",
    "a_{ij}",
    "q_{ij}",
    "x_{n_1}",
    r"\log_2 n",
    r"\sum_i a_i",
    r"\sum_{i=1}^n i",
    r"\int_0^1 f",
];

fn all() -> impl Iterator<Item = &'static str> {
    LETTERS.into_iter().chain(MORE).chain(RAISED)
}

/// The outline of the ink of `tex` in em from the left end of its baseline, y
/// pointing down.
fn outline(tex: &str) -> Bounds {
    draw_as(tex, false).ink().expect("it has ink")
}

/// Whether `found` pixels are the `right` ones: an em may be made a whole
/// number of them, and an edge is within a pixel.
fn near(found: usize, right: f64) -> bool {
    (found as f64 - right).abs() <= 1.5 + right * 0.015
}

#[test]
fn a_formula_in_a_line_is_one_row_of_the_fewest_cells_that_hold_it() {
    for cell in CELLS {
        for tex in all() {
            let set = set_in_line(tex);
            let found = pixels_in_line(tex, cell);
            let shape = outline(tex);
            let right = (shape.right - shape.left) * em(cell.1) * stands(&set, cell.1).scale;
            let fewest = |length: f64| (length / f64::from(cell.0)).ceil().max(1.0);
            let (least, most) = (fewest(right * 0.985 - 1.0), fewest(right * 1.015 + 1.0));
            let cells = (found.width / usize::from(cell.0)) as f64;
            assert!(
                (least..=most).contains(&cells),
                "{cells} cells, {least} to {most}: {tex} in {cell:?}"
            );
        }
    }
}

/// The row of pixels that the baseline of `tex` is above, in its picture. A
/// rule that stands on the baseline comes after it: its lower edge is between
/// two rows of pixels, also in a formula that is made smaller.
#[track_caller]
fn baseline_in(tex: &str, cell: (u16, u16)) -> usize {
    let found = pixels_in_line(&format!(r"{tex}\;\rule{{0.6em}}{{0.4em}}"), cell);
    // The last column may be covered in part.
    let ink = found.ink().unwrap();
    let opaque = |y: usize| found.at(ink.right - 1, y)[3];
    let rows = 0..usize::from(cell.1);
    let last = rows.rev().find(|y| opaque(*y) > 5).expect("the rule");
    assert!(
        opaque(last) >= 250,
        "not on a whole pixel: {tex} in {cell:?}"
    );
    last + 1
}

#[test]
fn a_formula_stands_on_the_baseline_of_the_text_or_as_far_above_it_as_it_must() {
    for cell in CELLS {
        for tex in LETTERS.into_iter().chain([r"\hat f", "f(x)", "j"]) {
            let raised = stands(&set_in_line(tex), cell.1).raised;
            let right = baseline(cell.1) - raised;
            assert_eq!(baseline_in(tex, cell), right, "{tex} in {cell:?}");
        }
    }
}

/// What a reader of mathematics meets in any paragraph.
#[test]
fn common_formulas_with_much_below_the_line_are_drawn_and_a_fraction_is_not() {
    for cell in ORDINARY {
        for tex in RAISED {
            let made = made_in_line(tex, cell).map(|made| made.rows);
            assert_eq!(made, Ok(1), "{tex} in {cell:?}");
        }
        let fraction = made_in_line(r"\frac{a}{b}", cell);
        assert_eq!(fraction, Err(NotDrawn::TooTall), "{cell:?}");
    }
}

/// A pixel less would make it smaller, and one more no larger; it has its ink
/// from the top of the row on, and not above it.
#[test]
fn one_that_reaches_too_far_below_is_raised_by_the_fewest_pixels_that_help() {
    // Some at the most there is, some at less.
    let mut at_most = [0, 0];
    for cell in CELLS {
        for tex in RAISED {
            let set = set_in_line(tex);
            let Stands { raised, scale } = stands(&set, cell.1);
            let most = most_raised(cell.1);
            assert!((1..=most).contains(&raised), "the premise: {tex} {cell:?}");
            let less = scale_at(&set, cell.1, raised - 1);
            assert!(less < scale, "the premise: {tex} in {cell:?}");
            at_most[usize::from(raised == most)] += 1;

            let right = baseline(cell.1) - raised;
            assert_eq!(baseline_in(tex, cell), right, "{tex} in {cell:?}");
            let ink = pixels_in_line(tex, cell);
            let ink = ink.extent(|[.., opaque]| opaque > 0).unwrap();
            let top = right as f64 + outline(tex).top * em(cell.1) * scale;
            assert!(top > -0.001, "the premise: {top}, {tex} in {cell:?}");
            assert!(
                (ink.top as f64 - top).abs() <= 1.0 + 0.015 * right as f64,
                "{ink:?}, not from {top}: {tex} in {cell:?}"
            );
        }
    }
    assert!(at_most.iter().all(|n| *n > 5), "the premise: {at_most:?}");
}

/// Letters, indices, powers and marks: a line of text has all of them on the
/// one baseline, none a pixel higher than the word beside it.
#[test]
fn what_is_no_larger_than_letters_stands_on_the_baseline_of_the_text() {
    for cell in ORDINARY {
        let right = baseline(cell.1);
        for tex in ["x", "x_1", "y^2", r"\bar{x}", "g", "f(x)"] {
            assert_eq!(baseline_in(tex, cell), right, "{tex} in {cell:?}");
        }
    }
}

/// Without anything beside it: the first and the last row of its ink say where
/// the baseline is between them.
#[test]
fn each_formula_alone_stands_there_too() {
    for cell in CELLS {
        for tex in all() {
            let ink = pixels_in_line(tex, cell).ink().unwrap();
            let shape = outline(tex);
            let long = shape.bottom - shape.top;
            let above = ink.height() as f64 * -shape.top / long;
            let found = ink.top as f64 + above;
            let raised = stands(&set_in_line(tex), cell.1).raised;
            let off = (found - (baseline(cell.1) - raised) as f64).abs();
            assert!(off <= 1.25, "{found}, {off} off: {tex} in {cell:?}");
        }
    }
}

#[test]
fn a_letter_in_a_line_is_as_large_as_in_a_block() {
    for cell in CELLS {
        for tex in ["x", "g", r"\bar{x}", "(x)", r"\alpha_i", r"\mathbb{R}"] {
            let [line, block] = [pixels_in_line(tex, cell), pixels(tex, cell, WIDE)];
            let line = line.extent(|[.., opaque]| opaque > 0).unwrap();
            let block = block.extent(|[.., opaque]| opaque > 0).unwrap();
            let (wide, high) = (line.width(), line.height());
            assert!(
                wide.abs_diff(block.width()) <= 1 && high.abs_diff(block.height()) <= 1,
                "{line:?}, {block:?}: {tex} in {cell:?}"
            );
        }
    }
}

/// What is done to a formula to fit it in the row.
#[derive(Debug, PartialEq)]
enum Done {
    Nothing,
    Raised,
    /// It may be raised as well.
    Smaller,
}

/// So much of an em above the baseline and below it, and what is done to it.
const HEIGHTS: [(f64, f64, Done); 10] = [
    (0.5, 0.0, Done::Nothing),
    (0.76, 0.0, Done::Nothing),
    (0.5, 0.2, Done::Nothing),
    (0.76, 0.2, Done::Nothing),
    (0.5, 0.28, Done::Raised),
    (0.3, 0.32, Done::Raised),
    (0.95, 0.0, Done::Smaller),
    (1.05, 0.1, Done::Smaller),
    (1.0, 0.3, Done::Smaller),
    // There is room above, but it is not raised by more than an eighth.
    (0.4, 0.5, Done::Smaller),
];

fn rule(wide: f64, above: f64, below: f64) -> String {
    format!(r"\rule[-{below}em]{{{wide}em}}{{{}em}}", above + below)
}

/// Both ways, by no more than it must.
#[test]
fn a_formula_is_made_smaller_only_if_raising_it_does_not_make_it_fit() {
    for cell in ORDINARY.into_iter().chain([(17, 34)]) {
        for (above, below, done) in HEIGHTS {
            let tex = rule(4.0, above, below);
            let Stands { raised, scale } = stands(&set_in_line(&tex), cell.1);
            let right = match (raised, scale == 1.0) {
                (0, true) => Done::Nothing,
                (_, true) => Done::Raised,
                (_, false) => Done::Smaller,
            };
            assert_eq!(right, done, "the premise: {tex} in {cell:?}");
            let ink = pixels_in_line(&tex, cell).ink().unwrap();
            let em = em(cell.1) * scale;
            assert!(near(ink.width(), 4.0 * em), "{ink:?}: {tex} in {cell:?}");
            let high = (above + below) * em;
            assert!(near(ink.height(), high), "{ink:?}: {tex} in {cell:?}");
        }
    }
}

#[test]
fn a_formula_that_would_be_too_small_to_read_is_too_tall() {
    for cell in ORDINARY {
        for tex in [
            r"\frac{a}{b}",
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\frac{\frac{a}{b}}{c}",
            r"\rule{1em}{3em}",
            r"\rule[-1em]{1em}{1em}",
        ] {
            let made = made_in_line(tex, cell);
            assert_eq!(made, Err(NotDrawn::TooTall), "{tex} in {cell:?}");
        }
        // At 0.7 of its size, a little more and a little less: one that is
        // not raised, and one that is raised by all there is.
        let (above, em) = (baseline(cell.1), em(cell.1));
        let below = (usize::from(cell.1) - above + most_raised(cell.1)) as f64;
        let above = above as f64;
        for (scale, is_made) in [(0.72, true), (0.68, false)] {
            for tex in [
                rule(1.0, above / em / scale, 0.0),
                rule(1.0, 0.1, below / em / scale),
            ] {
                let made = made_in_line(&tex, cell).map(|made| made.rows);
                let right = if is_made {
                    Ok(1)
                } else {
                    Err(NotDrawn::TooTall)
                };
                assert_eq!(made, right, "{tex} in {cell:?}");
            }
        }
    }
}

/// Each part of the outline is there, however faint its edge is.
#[test]
fn nothing_of_a_formula_is_cut_off() {
    for cell in CELLS {
        for tex in all() {
            let set = set_in_line(tex);
            let em = em(cell.1) * stands(&set, cell.1).scale;
            let shape = outline(tex);
            let ink = pixels_in_line(tex, cell);
            let ink = ink.extent(|[.., opaque]| opaque > 0).unwrap();
            let (wide, high) = (shape.right - shape.left, shape.bottom - shape.top);
            for (found, right) in [(ink.width(), wide * em), (ink.height(), high * em)] {
                // An edge that is in a pixel makes it one more, at each side.
                let within = right * 0.985 - 1.0..=right * 1.015 + 2.0;
                assert!(
                    within.contains(&(found as f64)),
                    "{found}, not {within:?}: {tex} in {cell:?}"
                );
            }
        }
    }
}

/// A rule is ink from edge to edge; what is left of its cells is shared.
#[test]
fn what_is_left_of_the_cells_is_shared_on_both_sides() {
    let mut most = 0;
    for cell in CELLS {
        for (wide, above) in [(0.3, 0.5), (1.1, 0.7), (2.3, 0.5), (3.7, 1.0)] {
            let tex = rule(wide, above, 0.0);
            let found = pixels_in_line(&tex, cell);
            let ink = found.extent(|[.., opaque]| opaque > 0).unwrap();
            let (left, right) = (ink.left, found.width - 1 - ink.right);
            // A part of a pixel is on one side.
            assert!(
                left.abs_diff(right) <= 2,
                "{left}, {right}: {tex} in {cell:?}"
            );
            assert!(left + right < usize::from(cell.0) + 2, "{tex} in {cell:?}");
            most = most.max(left);
        }
    }
    assert!(most > 5, "the premise: {most}");
}

/// The colour is that of every pixel with ink, and what has no ink has no
/// colour, so that the line under a selected formula is seen.
#[test]
fn the_ink_in_a_line_is_the_colour_asked_for_on_nothing() {
    for (red, green, blue) in [(0, 0, 0), (255, 255, 255), (200, 40, 90)] {
        let ink = Ink { red, green, blue };
        for cell in ORDINARY {
            let tex = r"\rule{1em}{0.5em}\hspace{2em}\rule{1em}{0.5em}";
            let made = formula_line_bitmap(&set_in_line(tex), look(cell, ink)).unwrap();
            let found = png_pixels::read(&made.png).unwrap();
            for pixel in &found.pixels {
                let near = |a: u8, b: u8| a.abs_diff(b) <= if pixel[3] == 255 { 0 } else { 2 };
                let same = near(pixel[0], red) && near(pixel[1], green) && near(pixel[2], blue);
                assert!(pixel[3] < 128 || same, "{pixel:?}, not {ink:?}");
            }
            let (found, right) = (covered(&found), em(cell.1).powi(2));
            let off = (found - right).abs() / right;
            assert!(off < 0.05, "{found} pixels of ink, not {right}: {cell:?}");
        }
    }
}

#[test]
fn what_a_formula_in_a_line_colours_itself_keeps_its_colour() {
    let square = r"\rule{0.7em}{0.7em}";
    let tex = format!(r"\textcolor{{#00ff00}}{{{square}}} {square}");
    for cell in ORDINARY {
        let found = pixels_in_line(&tex, cell);
        for colour in [[0, 255, 0], [INK.red, INK.green, INK.blue]] {
            let [red, green, blue] = colour;
            let is = |pixel: &&[u8; 4]| **pixel == [red, green, blue, 255];
            let part = found.pixels.iter().filter(is).count() as f64 / (0.7 * em(cell.1)).powi(2);
            // Those at the edges are left out.
            assert!(
                (0.7..1.05).contains(&part),
                "{part} of {colour:?} in {cell:?}"
            );
        }
    }
}

/// In text style, which has the limits of a sum beside it.
#[test]
fn it_is_set_as_the_svg_says_and_not_as_a_block() {
    let [line, block] = [false, true].map(|block| formula_svg(r"\lim_{n} x", block).unwrap());
    assert!(line.width > block.width, "the premise");
    let made = |set: &FormulaSvg| formula_line_bitmap(set, look((9, 17), INK));
    let line = made(&line).unwrap();
    assert!(made(&block).is_ok_and(|block| block.cols < line.cols) || made(&block).is_err());
}

#[test]
fn what_is_no_formula_is_invalid() {
    for tex in [r"\nosuch", "{", r"\frac{a}", "", " ", r"\phantom{x}"] {
        assert_eq!(formula_svg(tex, false), Err(NotDrawn::Invalid), "{tex:?}");
    }
    let good = set_in_line("x");
    let with = |change: &dyn Fn(&mut FormulaSvg)| {
        let mut set = good.clone();
        change(&mut set);
        formula_line_bitmap(&set, look((9, 17), INK))
    };
    assert!(with(&|_| {}).is_ok(), "the premise");
    assert_eq!(
        with(&|set| set.svg = "no svg".into()),
        Err(NotDrawn::Invalid)
    );
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        for made in [
            with(&|set| set.width = wrong),
            with(&|set| set.height = wrong),
        ] {
            assert_eq!(made, Err(NotDrawn::Invalid), "{wrong}");
        }
    }
}
