//! The SVG of a formula as a PNG of whole cells.
//!
//! The only module that names `resvg`, which reads the SVG and paints it.
//! The size of the picture is found out first, from the size the formula says
//! it has: what is refused costs nothing. The ink is given as a style, so the
//! SVG is read as it is written.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{ImageHrefResolver, Options, Resolvers, Tree};

use crate::{Bitmap, FormulaSvg, Ink, MAX_BITMAP_SIDE, NotDrawn, PictureLook, forced, net};

/// The part of a cell's height that an em is.
const EM: f64 = 0.94;

/// The least and the most pixels of an em, before a formula is made smaller.
const EM_PIXELS: (f64, f64) = (8.0, 64.0);

/// The part of its size that a formula is made smaller to at the least.
const SMALLEST: f64 = 0.5;

/// See [`formula_bitmap`](crate::formula_bitmap).
pub(crate) fn png(set: &FormulaSvg, look: PictureLook, cols: usize) -> Result<Bitmap, NotDrawn> {
    let size = Size::of(set, look, cols)?;
    let png = net::caught(|| {
        forced::check(&set.svg);
        painted(&set.svg, look.ink, &size)
    });
    Ok(Bitmap {
        png: png.flatten().ok_or(NotDrawn::Invalid)?,
        cols: size.across.cells,
        rows: size.down.cells,
    })
}

/// A side of a picture.
struct Side {
    /// The pixels of a cell on it.
    cell: u16,
    /// The most cells there may be.
    most: u16,
    /// The pixels of the formula.
    ink: f64,
    /// The cells that hold it, once its scale is known.
    cells: u16,
}

impl Side {
    /// The side of a formula that is `ink` pixels long at its whole size.
    fn new(ink: f64, cell: u16) -> Result<Side, NotDrawn> {
        // Not `<=`: a length that is no number is wrong too.
        let right = ink > 0.0 && ink.is_finite() && cell > 0;
        if !right {
            return Err(NotDrawn::Invalid);
        }
        let most = MAX_BITMAP_SIDE / u32::from(cell);
        let most = u16::try_from(most).unwrap_or(u16::MAX);
        let side = Side {
            cell,
            most,
            ink,
            cells: 0,
        };
        if side.cells_at(SMALLEST) > f64::from(most) {
            return Err(NotDrawn::TooLarge);
        }
        Ok(side)
    }

    /// The cells that hold the formula at `scale`.
    fn cells_at(&self, scale: f64) -> f64 {
        (self.ink * scale / f64::from(self.cell)).ceil().max(1.0)
    }

    /// The scale at which the formula fits the most cells there may be.
    fn fitting(&self) -> f64 {
        let most = f64::from(self.most);
        if self.cells_at(1.0) <= most {
            return 1.0;
        }
        most * f64::from(self.cell) / self.ink
    }

    /// Gives the formula its `scale`, at which it fits.
    fn scale(&mut self, scale: f64) {
        // The rounding of a scale that fills the cells may ask for one more.
        self.cells = (self.cells_at(scale) as u16).min(self.most);
        self.ink *= scale;
    }

    fn pixels(&self) -> u32 {
        u32::from(self.cells) * u32::from(self.cell)
    }

    /// The pixels before the formula, which is in the middle; whole ones, so
    /// it is as sharp wherever it is.
    fn before(&self) -> f64 {
        ((f64::from(self.pixels()) - self.ink) / 2.0)
            .floor()
            .max(0.0)
    }
}

/// How large a picture is, and the formula in it.
struct Size {
    across: Side,
    down: Side,
}

impl Size {
    /// The size of `set` for `look`, made smaller to be no wider than `cols`
    /// columns.
    fn of(set: &FormulaSvg, look: PictureLook, cols: usize) -> Result<Size, NotDrawn> {
        let em = (EM * f64::from(look.cell.height)).clamp(EM_PIXELS.0, EM_PIXELS.1);
        let mut across = Side::new(set.width * em, look.cell.width)?;
        let mut down = Side::new(set.height * em, look.cell.height)?;
        let least = across.cells_at(SMALLEST) as usize;
        if cols < least {
            return Err(NotDrawn::TooNarrow { needs: least });
        }
        across.most = across.most.min(u16::try_from(cols).unwrap_or(u16::MAX));
        let scale = across.fitting().min(down.fitting());
        across.scale(scale);
        down.scale(scale);
        Ok(Size { across, down })
    }
}

/// The PNG of `svg`, whose `currentColor` is `ink`. None for what is no SVG.
fn painted(svg: &str, ink: Ink, size: &Size) -> Option<Vec<u8>> {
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
    let tree = Tree::from_str(svg, &options, &resolvers).ok()?;
    let part = |side: &Side, whole: f32| (side.ink / f64::from(whole)) as f32;
    let place = Transform::from_row(
        part(&size.across, tree.size().width()),
        0.0,
        0.0,
        part(&size.down, tree.size().height()),
        size.across.before() as f32,
        size.down.before() as f32,
    );
    let mut pixels = Pixmap::new(size.across.pixels(), size.down.pixels())?;
    resvg::render(&tree, place, &mut pixels.as_mut());
    pixels.encode_png().ok()
}
