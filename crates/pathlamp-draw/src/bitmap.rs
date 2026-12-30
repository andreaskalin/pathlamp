//! The SVG of a formula as a PNG of whole cells.
//!
//! The only module that names `resvg`, which reads the SVG and paints it.
//! The size of the picture is found out before it is painted, from the size the
//! formula says it has: what is refused takes no pixels. Only how wide one in a
//! line of text is comes from the outlines: a letter is given more width than
//! its ink has, and the rest would be a gap in the text. The ink is given as a
//! style, so the SVG is read as it is written.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{ImageHrefResolver, Options, Resolvers, Tree};

use crate::{
    Bitmap, CellPixels, FormulaSvg, Ink, MAX_BITMAP_SIDE, NotDrawn, PictureLook, forced, net,
};

/// The part of a cell's height that an em is.
const EM: f64 = 0.94;

/// The least and the most pixels of an em, before a formula is made smaller.
const EM_PIXELS: (f64, f64) = (8.0, 64.0);

/// The part of its size that a formula is made smaller to at the least.
const SMALLEST: f64 = 0.5;

/// The same within a line of text. `E = mc^2` was easy to read so in cells of
/// 9 by 17 pixels; a fraction, which would be smaller, was not.
const SMALLEST_IN_LINE: f64 = 0.7;

/// The part of a cell's height that is above the baseline of the letters in
/// it. No terminal tells it: it is 0.73 to 0.80 with the fonts we know.
const BASELINE: f64 = 0.77;

/// The part of a cell's height that a formula may stand above that baseline.
/// Chosen from screenshots: `x_j` and a small sum, which have too little room
/// below it, are then large enough to read, and still look as on the line.
const MOST_RAISED: f64 = 1.0 / 8.0;

/// See [`formula_bitmap`](crate::formula_bitmap).
pub(crate) fn png(set: &FormulaSvg, look: PictureLook, cols: usize) -> Result<Bitmap, NotDrawn> {
    let size = Size::in_room(set, look.cell, cols)?;
    painted(set, look.ink, |_| Ok(size))
}

/// See [`formula_line_bitmap`](crate::formula_line_bitmap).
pub(crate) fn line_png(set: &FormulaSvg, look: PictureLook) -> Result<Bitmap, NotDrawn> {
    let (down, scale) = in_line(set, look.cell)?;
    painted(set, look.ink, |tree| {
        let across = across_in_line(set, look.cell, scale, tree)?;
        Ok(Size { across, down })
    })
}

/// The picture of `set`, as large as `size` says of its outlines.
fn painted(
    set: &FormulaSvg,
    ink: Ink,
    size: impl FnOnce(&Tree) -> Result<Size, NotDrawn>,
) -> Result<Bitmap, NotDrawn> {
    let made = net::caught(|| {
        forced::check(&set.svg);
        let tree = read(&set.svg, ink).ok_or(NotDrawn::Invalid)?;
        let size = size(&tree)?;
        Ok(Bitmap {
            png: png_of(&tree, &size).ok_or(NotDrawn::Invalid)?.into(),
            cols: size.across.cells,
            rows: size.down.cells,
        })
    });
    made.unwrap_or(Err(NotDrawn::Invalid))
}

/// A side of a formula at its whole size, and the cells there may be for it.
struct Side {
    /// The pixels of a cell on it.
    cell: u16,
    /// The most cells there may be.
    most: u16,
    /// The pixels of the formula.
    ink: f64,
}

impl Side {
    /// The side of a formula that is `ink` pixels long.
    fn new(ink: f64, cell: u16) -> Result<Side, NotDrawn> {
        // Not `<=`: a length that is no number is wrong too.
        let right = ink > 0.0 && ink.is_finite() && cell > 0;
        if !right {
            return Err(NotDrawn::Invalid);
        }
        let most = MAX_BITMAP_SIDE / u32::from(cell);
        let most = u16::try_from(most).unwrap_or(u16::MAX);
        Ok(Side { cell, most, ink })
    }

    /// The cells that hold the formula at `scale`.
    fn cells_at(&self, scale: f64) -> f64 {
        (self.ink * scale / f64::from(self.cell)).ceil().max(1.0)
    }

    /// The same, if there may be so many.
    fn allowed_at(&self, scale: f64) -> Result<f64, NotDrawn> {
        let cells = self.cells_at(scale);
        if cells > f64::from(self.most) {
            return Err(NotDrawn::TooLarge);
        }
        Ok(cells)
    }

    /// The scale at which the formula fits the most cells there may be.
    fn fitting(&self) -> f64 {
        fitting(self.ink, f64::from(self.most) * f64::from(self.cell))
    }

    /// The formula at `scale`, at which it fits, in the middle of its cells: a
    /// whole number of pixels before it, so it is as sharp wherever it is.
    fn placed(&self, scale: f64) -> Placed {
        // The rounding of a scale that fills the cells may ask for one more.
        let cells = (self.cells_at(scale) as u16).min(self.most);
        let pixels = u32::from(cells) * u32::from(self.cell);
        let ink = self.ink * scale;
        let before = ((f64::from(pixels) - ink) / 2.0).floor().max(0.0);
        Placed {
            cells,
            pixels,
            ink,
            before,
        }
    }
}

/// The scale at which what is `long` fits in `room`; 1 when it does.
fn fitting(long: f64, room: f64) -> f64 {
    if long <= room { 1.0 } else { room / long }
}

/// A side of a picture, with the formula in it.
struct Placed {
    cells: u16,
    pixels: u32,
    /// The pixels of the formula, with the space it has at its ends.
    ink: f64,
    /// Those before it. Below zero where that space is cut off.
    before: f64,
}

/// How large a picture is, and where the formula is in it.
struct Size {
    across: Placed,
    down: Placed,
}

impl Size {
    /// The size of `set` in a room, made smaller to be no wider than `cols`
    /// columns.
    fn in_room(set: &FormulaSvg, cell: CellPixels, cols: usize) -> Result<Size, NotDrawn> {
        let em = em(cell);
        let mut across = Side::new(set.width * em, cell.width)?;
        let least = across.allowed_at(SMALLEST)? as usize;
        let down = Side::new(set.height * em, cell.height)?;
        down.allowed_at(SMALLEST)?;
        if cols < least {
            return Err(NotDrawn::TooNarrow { needs: least });
        }
        across.most = across.most.min(u16::try_from(cols).unwrap_or(u16::MAX));
        let scale = across.fitting().min(down.fitting());
        Ok(Size {
            across: across.placed(scale),
            down: down.placed(scale),
        })
    }
}

/// Where `set` is in the row of a line, and its scale: on the baseline of the
/// text, or raised by the fewest pixels that make it the largest, and made
/// smaller to fit the row above its own baseline and below it.
fn in_line(set: &FormulaSvg, cell: CellPixels) -> Result<(Placed, f64), NotDrawn> {
    let em = em(cell);
    let down = Side::new(set.height * em, cell.height)?;
    if down.most == 0 {
        return Err(NotDrawn::TooLarge);
    }
    if !(0.0..=set.height).contains(&set.depth) {
        return Err(NotDrawn::Invalid);
    }
    let row = f64::from(cell.height);
    let below = set.depth * em;
    let above = down.ink - below;
    let scale_on = |baseline: f64| fitting(above, baseline).min(fitting(below, row - baseline));
    // Whole pixels, so that what stands on the baseline is sharp.
    let mut baseline = (BASELINE * row).round();
    let mut scale = scale_on(baseline);
    let highest = baseline - (MOST_RAISED * row).round();
    let mut raised = baseline;
    while scale < 1.0 && raised > highest {
        raised -= 1.0;
        if scale_on(raised) > scale {
            (baseline, scale) = (raised, scale_on(raised));
        }
    }
    if scale < SMALLEST_IN_LINE {
        return Err(NotDrawn::TooTall);
    }
    let down = Placed {
        cells: 1,
        pixels: cell.height.into(),
        ink: down.ink * scale,
        before: baseline - above * scale,
    };
    Ok((down, scale))
}

/// The columns of `set` in a line at `scale`: the fewest that hold the ink of
/// its outlines, with that in the middle of them.
fn across_in_line(
    set: &FormulaSvg,
    cell: CellPixels,
    scale: f64,
    tree: &Tree,
) -> Result<Placed, NotDrawn> {
    let whole = Side::new(set.width * em(cell), cell.width)?;
    let ink = tree.root().abs_stroke_bounding_box();
    let ink = ink.ok_or(NotDrawn::Invalid)?;
    let pixels = |length: f32| f64::from(length) * whole.ink / f64::from(tree.size().width());
    let across = Side::new(pixels(ink.width()), cell.width)?;
    across.allowed_at(scale)?;
    let placed = across.placed(scale);
    let left = pixels(ink.left()) * scale;
    // On whole pixels as in a room, so that a letter looks the same in both,
    // unless its ink has no place to spare for that.
    let as_in_a_room = (placed.before - left).round();
    let ink_there = as_in_a_room + left..=as_in_a_room + left + placed.ink;
    let fits = *ink_there.start() >= 0.0 && *ink_there.end() <= f64::from(placed.pixels);
    Ok(Placed {
        ink: whole.ink * scale,
        before: if fits {
            as_in_a_room
        } else {
            placed.before - left
        },
        ..placed
    })
}

/// The pixels of an em in a cell, before a formula is made smaller.
fn em(cell: CellPixels) -> f64 {
    (EM * f64::from(cell.height)).clamp(EM_PIXELS.0, EM_PIXELS.1)
}

/// The outlines of `svg`, whose `currentColor` is `ink`. None for what is no
/// SVG.
fn read(svg: &str, ink: Ink) -> Option<Tree> {
    let Ink { red, green, blue } = ink;
    let options = Options {
        style_sheet: Some(format!("svg {{ color: rgb({red}, {green}, {blue}) }}")),
        ..Options::default()
    };
    // The library's own open files, and pictures within the SVG.
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    Tree::from_str(svg, &options, &resolvers).ok()
}

/// The PNG of `tree`, `size` large.
fn png_of(tree: &Tree, size: &Size) -> Option<Vec<u8>> {
    let part = |side: &Placed, whole: f32| (side.ink / f64::from(whole)) as f32;
    let place = Transform::from_row(
        part(&size.across, tree.size().width()),
        0.0,
        0.0,
        part(&size.down, tree.size().height()),
        size.across.before as f32,
        size.down.before as f32,
    );
    let mut pixels = Pixmap::new(size.across.pixels, size.down.pixels)?;
    resvg::render(tree, place, &mut pixels.as_mut());
    pixels.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: PictureLook = PictureLook {
        cell: CellPixels {
            width: 9,
            height: 17,
        },
        ink: Ink {
            red: 0,
            green: 0,
            blue: 0,
        },
    };

    fn set(width: f64, height: f64, depth: f64) -> FormulaSvg {
        FormulaSvg {
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1">
                <path d="M0 0h1v1h-1z"/></svg>"#
                .into(),
            width,
            height,
            depth,
        }
    }

    /// Its side is over the limit as well, but no other cell would help.
    #[test]
    fn a_formula_of_any_height_is_too_tall_for_a_line() {
        for height in [2.0, 200.0, 1000.0] {
            for depth in [0.0, height / 2.0, height] {
                let given = line_png(&set(1.0, height, depth), LOOK);
                assert_eq!(given, Err(NotDrawn::TooTall), "{height}, {depth}");
            }
        }
    }

    /// It is made smaller to fit the row, and then has fewer columns.
    #[test]
    fn a_formula_is_as_wide_as_it_is_after_it_is_made_smaller() {
        let whole = |height| line_png(&set(270.0, height, 0.0), LOOK);
        assert_eq!(whole(0.7), Err(NotDrawn::TooLarge), "the premise");
        assert!(whole(1.1).is_ok_and(|made| made.cols > 350));
    }

    #[test]
    fn a_baseline_that_is_not_within_the_formula_is_invalid() {
        assert!(line_png(&set(1.0, 0.7, 0.2), LOOK).is_ok(), "the premise");
        for depth in [-0.1, 0.8, f64::NAN, f64::INFINITY] {
            let given = line_png(&set(1.0, 0.7, depth), LOOK);
            assert_eq!(given, Err(NotDrawn::Invalid), "{depth}");
        }
    }
}
