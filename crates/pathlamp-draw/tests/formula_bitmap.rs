//! A formula's bitmap: whole cells, the size and the colour of the ink, and
//! what a picture is that has less room than it wants (markdown 6,
//! formula-bitmaps).
//!
//! A `\rule` is ink of a size in em that is known beforehand; for other
//! formulas the outlines are measured (`test-support/svg.rs`).

#![cfg(feature = "pictures")]

mod bitmap_common;
mod formula_common;

use bitmap_common::{CELLS, INK, WIDE, bitmap, covered, look, made, pixels, set, size_in};
use formula_common::draw;
use pathlamp_draw::{Ink, NotDrawn, formula_bitmap};

/// The pixels of an em in a cell of `height`.
fn em(height: u16) -> f64 {
    (0.94 * f64::from(height)).clamp(8.0, 64.0)
}

/// Whether `found` pixels are the `right` ones: an em may be made a whole
/// number of them, and an edge is within a pixel.
fn near(found: usize, right: f64) -> bool {
    (found as f64 - right).abs() <= 1.5 + right * 0.015
}

const FORMULAS: [&str; 8] = [
    "x",
    r"\frac{a+b}{c}",
    r"\sqrt[3]{\frac{x}{y}}",
    r"\begin{pmatrix} a & b \\ c & d \\ e & f \end{pmatrix}",
    r"\sum_{i=1}^{n} f_i = \int_0^\infty e^{-x^2} \, dx",
    r"\begin{cases} 1 & x > 0 \\ 0 & \text{otherwise} \end{cases}",
    r"\ce{2H2 + O2 -> 2H2O}",
    r"\underbrace{a+b}_{f}",
];

#[test]
fn a_bitmap_has_the_fewest_whole_cells_that_hold_the_formula() {
    for cell in CELLS.into_iter().chain([(7, 15), (11, 11), (30, 20)]) {
        for tex in FORMULAS {
            let bitmap = bitmap(tex, cell, WIDE);
            size_in(&bitmap, cell);
            let set = set(tex);
            for (cells, em_long, pixels) in [
                (bitmap.cols, set.width, cell.0),
                (bitmap.rows, set.height, cell.1),
            ] {
                let right = em_long * em(cell.1);
                let fewest = |length: f64| (length / f64::from(pixels)).ceil().max(1.0);
                let (least, most) = (fewest(right * 0.985 - 1.0), fewest(right * 1.015 + 1.0));
                let within = (least..=most).contains(&f64::from(cells));
                assert!(
                    within,
                    "{cells} cells, {least} to {most}: {tex} in {cell:?}"
                );
            }
        }
    }
}

#[test]
fn the_ink_is_as_large_as_an_em_of_the_cells_height_makes_it() {
    for cell in CELLS {
        let em = em(cell.1);
        for (tex, wide, high) in [
            (r"\rule{10em}{2em}", 10.0, 2.0),
            (r"\rule{1em}{7em}", 1.0, 7.0),
        ] {
            let ink = pixels(tex, cell, WIDE).ink().unwrap();
            assert!(near(ink.width(), wide * em), "{ink:?}: {tex} in {cell:?}");
            assert!(near(ink.height(), high * em), "{ink:?}: {tex} in {cell:?}");
        }
    }
}

/// Letters that reach past the box they are set in too, at every side.
#[test]
fn no_ink_is_cut_off_at_an_edge() {
    for tex in FORMULAS.into_iter().chain([
        "f",
        "j",
        r"\boldsymbol{f}",
        r"x\mathbfit{f}",
        r"\mathcal{Y}",
        r"\cancel{\frac{a}{b}}",
        r"\mathllap{abc}",
        r"\mathrlap{abc}",
        r"\smash{\frac{a}{b}}",
        r"\rotatebox{45}{fff}",
        r"\boxed{f}",
    ]) {
        let right = draw(tex).ink().unwrap();
        for cell in [(9, 17), (20, 40), (34, 68)] {
            let em = em(cell.1);
            let ink = pixels(tex, cell, WIDE).extent(|[.., opaque]| opaque > 0);
            let ink = ink.unwrap_or_else(|| panic!("no ink: {tex}"));
            let (wide, high) = (right.right - right.left, right.bottom - right.top);
            for (found, right) in [(ink.width(), wide * em), (ink.height(), high * em)] {
                // An edge that is in a pixel makes it one more, at each side.
                let within = right * 0.985 - 1.0..=right * 1.015 + 2.0;
                let found = found as f64;
                assert!(
                    within.contains(&found),
                    "{found}, not {within:?}: {tex} in {cell:?}"
                );
            }
        }
    }
}

/// The colour is that of every pixel with ink, those at an edge too, and what
/// has no ink has no colour: it is as large as the ink asked for and no more.
#[test]
fn the_ink_is_the_colour_asked_for_on_nothing() {
    let inks = [(0, 0, 0), (255, 255, 255), (200, 40, 90), (1, 254, 128)];
    for (red, green, blue) in inks {
        let ink = Ink { red, green, blue };
        for cell in CELLS {
            for tex in [
                r"\rule{1em}{1em}\hspace{3em}\rule{1em}{1em}",
                r"\cancel{x} + \boxed{y}",
            ] {
                let made = formula_bitmap(&set(tex), look(cell, ink), WIDE).unwrap();
                let found = bitmap_common::png_pixels::read(&made.png).unwrap();
                let opaque = found.pixels.iter().filter(|p| p[3] == 255);
                assert!(opaque.clone().count() > 3, "{tex} in {cell:?}");
                for pixel in &found.pixels {
                    let near = |a: u8, b: u8| a.abs_diff(b) <= if pixel[3] == 255 { 0 } else { 2 };
                    let same = near(pixel[0], red) && near(pixel[1], green) && near(pixel[2], blue);
                    assert!(pixel[3] < 128 || same, "{pixel:?}, not {ink:?}: {tex}");
                }
                if tex.starts_with(r"\rule") {
                    let (found, right) = (covered(&found), 2.0 * em(cell.1).powi(2));
                    let off = (found - right).abs() / right;
                    assert!(off < 0.04, "{found} pixels of ink, not {right}: {cell:?}");
                }
            }
        }
    }
}

#[test]
fn what_a_formula_colours_itself_keeps_its_colour() {
    let square = r"\rule{1em}{1em}";
    let tex = format!(
        r"\textcolor{{red}}{{{square}}} {square} \textcolor{{#00ff00}}{{{square}}} {square}"
    );
    for cell in CELLS {
        let pixels = pixels(&tex, cell, WIDE);
        let one = em(cell.1).powi(2);
        let ink = [INK.red, INK.green, INK.blue];
        for (colour, squares) in [([255, 0, 0], 1.0), ([0, 255, 0], 1.0), (ink, 2.0)] {
            let [red, green, blue] = colour;
            let same = pixels
                .pixels
                .iter()
                .filter(|p| **p == [red, green, blue, 255]);
            let part = same.count() as f64 / one / squares;
            // Those at the edges are left out.
            assert!(
                (0.75..1.04).contains(&part),
                "{part} of {colour:?} in {cell:?}"
            );
        }
    }
}

// ---- Less room than it wants ----

/// 35.5 columns in cells of 9 by 17.
const LONG: &str = r"\rule{20em}{4em}";

#[test]
fn a_formula_with_room_enough_is_the_same_however_much_there_is() {
    let right = bitmap(LONG, (9, 17), 36);
    assert_eq!((right.cols, right.rows), (36, 4));
    for cols in [37, 80, WIDE, usize::MAX] {
        assert!(bitmap(LONG, (9, 17), cols) == right, "{cols}");
    }
}

/// Both ways, by no more than it must, and to half its size at the least.
#[test]
fn a_formula_that_is_too_wide_is_made_smaller_to_fit() {
    let full = 20.0 * em(17);
    for cols in 18..=35 {
        let bitmap = bitmap(LONG, (9, 17), cols);
        assert_eq!(usize::from(bitmap.cols), cols);
        let ink = pixels(LONG, (9, 17), cols).ink().unwrap();
        let scale = ink.width() as f64 / full;
        assert!(ink.width() + 3 >= cols * 9, "{ink:?} in {cols} columns");
        assert!((0.49..1.0).contains(&scale), "{scale} in {cols} columns");
        let high = 4.0 * em(17) * scale;
        assert!(near(ink.height(), high), "{ink:?} in {cols} columns");
        let rows = (high / 17.0 - 0.1).ceil();
        assert!(f64::from(bitmap.rows) - rows <= 1.0, "{} rows", bitmap.rows);
    }
}

#[test]
fn a_formula_that_would_be_under_half_its_size_is_too_narrow() {
    for cols in 0..18 {
        let right = Err(NotDrawn::TooNarrow { needs: 18 });
        assert_eq!(made(LONG, (9, 17), cols), right, "{cols}");
    }
}

#[test]
fn what_too_narrow_needs_is_the_least_width_a_formula_fits() {
    for cell in CELLS {
        for tex in FORMULAS {
            for cols in 0..200 {
                let Err(why) = made(tex, cell, cols) else {
                    break;
                };
                let NotDrawn::TooNarrow { needs } = why else {
                    panic!("{why:?} in {cols} columns: {tex}");
                };
                assert!(needs > cols, "{needs} for {cols} columns: {tex}");
                assert!(usize::from(bitmap(tex, cell, needs).cols) <= needs, "{tex}");
                assert_eq!(made(tex, cell, needs - 1), Err(why), "{tex}");
            }
        }
    }
}
