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

/// Where a formula stands in the row of a line, and how large it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stands {
    /// The pixels from its baseline up to that of the text.
    pub raised: usize,
    /// The part of its whole size that it has.
    pub scale: f64,
}

/// The pixels of an em in a cell of `height`, before a formula is made smaller.
pub fn em(height: u16) -> f64 {
    (0.94 * f64::from(height)).clamp(8.0, 64.0)
}

/// The row of pixels that the baseline of the text is above, in a cell of
/// `height`.
pub fn baseline(height: u16) -> usize {
    (0.77 * f64::from(height)).round() as usize
}

/// The most pixels a formula is raised by: an eighth of `height`, a half
/// rounded up.
pub fn most_raised(height: u16) -> usize {
    (usize::from(height) + 4) / 8
}

/// The size that `set` has if it is raised by `raised` pixels: whole, or what
/// fits both above its baseline and below it.
pub fn scale_at(set: &FormulaSvg, height: u16, raised: usize) -> f64 {
    let above = baseline(height) - raised;
    let below = usize::from(height) - above;
    let parts = [(above, set.height - set.depth), (below, set.depth)];
    let inked = parts.into_iter().filter(|(_, long)| *long > 0.0);
    let fits = inked.map(|(room, long)| room as f64 / (long * em(height)));
    fits.fold(1.0, f64::min)
}

/// Raised by as little as gives it the largest size it can have.
pub fn stands(set: &FormulaSvg, height: u16) -> Stands {
    let sizes: Vec<f64> = (0..=most_raised(height))
        .map(|raised| scale_at(set, height, raised))
        .collect();
    let scale = sizes.iter().copied().fold(0.0, f64::max);
    let raised = sizes.iter().position(|size| *size == scale).unwrap();
    Stands { raised, scale }
}

/// The row of pixels that the baseline of `tex` is above, in its picture. A
/// rule that stands on the baseline comes after it: its lower edge is between
/// two rows of pixels, also in a formula that is made smaller.
#[track_caller]
pub fn baseline_in(tex: &str, cell: (u16, u16)) -> usize {
    let ruled = format!(r"{tex}\;\rule{{0.6em}}{{0.4em}}");
    let places = [tex, &ruled].map(|tex| stands(&set_in_line(tex), cell.1));
    assert_eq!(places[0], places[1], "the premise: {tex} in {cell:?}");
    let found = pixels_in_line(&ruled, cell);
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
