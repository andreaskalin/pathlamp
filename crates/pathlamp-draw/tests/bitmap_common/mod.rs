//! What the tests of a formula's bitmap share: a formula made into one, and
//! its pixels.

#![allow(dead_code)]

#[path = "../../../../test-support/png_pixels.rs"]
pub mod png_pixels;

use pathlamp_draw::{
    Bitmap, CellPixels, FormulaSvg, Ink, NotDrawn, PictureLook, formula_bitmap,
    formula_line_bitmap, formula_svg,
};
use png_pixels::Pixels;

pub const INK: Ink = Ink {
    red: 200,
    green: 40,
    blue: 90,
};

/// The cells of the terminals the size was looked at in.
pub const CELLS: [(u16, u16); 2] = [(9, 17), (20, 40)];

/// More columns than any formula here needs.
pub const WIDE: usize = 10_000;

pub fn look((width, height): (u16, u16), ink: Ink) -> PictureLook {
    let cell = CellPixels { width, height };
    PictureLook { cell, ink }
}

pub fn set(tex: &str) -> FormulaSvg {
    formula_svg(tex, true).unwrap_or_else(|why| panic!("{why:?}: {tex}"))
}

/// The formula `tex` as within a line of text.
pub fn set_in_line(tex: &str) -> FormulaSvg {
    formula_svg(tex, false).unwrap_or_else(|why| panic!("{why:?}: {tex}"))
}

pub fn made_in_line(tex: &str, cell: (u16, u16)) -> Result<Bitmap, NotDrawn> {
    formula_line_bitmap(&set_in_line(tex), look(cell, INK))
}

/// The pixels of the formula `tex` within a line of text, whose picture is one
/// row of whole cells.
#[track_caller]
pub fn pixels_in_line(tex: &str, cell: (u16, u16)) -> Pixels {
    let bitmap = made_in_line(tex, cell);
    let bitmap = bitmap.unwrap_or_else(|why| panic!("{why:?}: {tex} in {cell:?}"));
    size_in(&bitmap, cell);
    assert_eq!(bitmap.rows, 1, "{tex} in {cell:?}");
    png_pixels::read(&bitmap.png).unwrap_or_else(|wrong| panic!("{wrong}: {tex}"))
}

pub fn made(tex: &str, cell: (u16, u16), cols: usize) -> Result<Bitmap, NotDrawn> {
    formula_bitmap(&set(tex), look(cell, INK), cols)
}

#[track_caller]
pub fn bitmap(tex: &str, cell: (u16, u16), cols: usize) -> Bitmap {
    let made = made(tex, cell, cols);
    made.unwrap_or_else(|why| panic!("{why:?}: {tex} in {cols} cells of {cell:?}"))
}

/// The size of `bitmap` in pixels, which is that of its cells.
#[track_caller]
pub fn size_in(bitmap: &Bitmap, (width, height): (u16, u16)) -> (usize, usize) {
    let size = png_pixels::size(&bitmap.png).unwrap();
    let cells = |count: u16, pixels: u16| usize::from(count) * usize::from(pixels);
    let expected = (cells(bitmap.cols, width), cells(bitmap.rows, height));
    assert_eq!(size, expected, "{} by {}", bitmap.cols, bitmap.rows);
    assert!(size.0 > 0 && size.1 > 0, "{size:?}");
    size
}

/// The pixels of the formula `tex`, whose size is that of its cells.
#[track_caller]
pub fn pixels(tex: &str, cell: (u16, u16), cols: usize) -> Pixels {
    let bitmap = bitmap(tex, cell, cols);
    size_in(&bitmap, cell);
    png_pixels::read(&bitmap.png).unwrap_or_else(|wrong| panic!("{wrong}: {tex}"))
}

/// How many pixels of ink there are, those that are partly covered by their
/// part.
pub fn covered(pixels: &Pixels) -> f64 {
    let opaque = pixels.pixels.iter().map(|p| f64::from(p[3]) / 255.0);
    opaque.sum()
}
