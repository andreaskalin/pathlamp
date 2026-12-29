//! Drawings: the source of a mermaid diagram into rows of text, and the TeX
//! of a formula into an SVG, and that into a bitmap; and an image file into
//! a bitmap.
//!
//! This is a pure crate that performs no I/O. It knows nothing of the
//! document model or of colours: a row is a list of [`Run`]s, and a run
//! says what it is part of, so the client picks its style. It is the only
//! crate that names a drawing library, and no type of that library is
//! part of what it offers, so the library can be replaced.

use std::sync::Arc;

#[cfg(feature = "pictures")]
mod bitmap;
mod fit;
mod forced;
#[cfg(feature = "pictures")]
mod formula;
#[cfg(feature = "pictures")]
mod image;
mod mermaid;
mod net;
mod stand_in;

pub use fit::fitted;
#[doc(hidden)]
pub use forced::panic_on;
pub use net::is_drawing;

/// The longest source that is read, in bytes. A longer one is
/// [`NotDrawn::TooLarge`] before the drawing library sees it.
pub const MAX_SOURCE: usize = 64 * 1024;

/// The longest TeX that is read, in bytes. A longer one is
/// [`NotDrawn::TooLarge`] before the library that sets it sees it.
pub const MAX_TEX: usize = 4 * 1024;

/// The longest side of a [`Bitmap`], in pixels. What would be longer is
/// [`NotDrawn::TooLarge`] before there is memory for it.
pub const MAX_BITMAP_SIDE: u32 = 4096;

/// The longest image file that is read, in bytes. A longer one is
/// [`NotDrawn::TooLarge`].
pub const MAX_IMAGE_BYTES: usize = 64 << 20;

/// The longest side of an image that is decoded, in pixels.
pub const MAX_IMAGE_SIDE: u32 = 16_384;

/// The most pixels of an image that is decoded.
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;

/// The longest chunk of a WebP that is decoded as a lossless picture, in
/// bytes: a longer one is [`NotDrawn::TooLarge`]. What it costs to decode
/// one grows with the codes its bytes hold.
pub const MAX_LOSSLESS_BYTES: usize = 3 << 19;

/// The characters a diagram is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyphs {
    /// Box drawing characters.
    Unicode,
    /// ASCII only. A label keeps its own characters.
    Ascii,
}

/// What a run is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// The outline of a node, or the bar of a task.
    Node,
    /// A line between nodes, a message or a lifeline, with its ends.
    Edge,
    /// Text of the diagram.
    Label,
    /// The frame round a group of nodes, and its title.
    Group,
    /// Nothing: spaces only.
    Blank,
}

/// Part of a row with one role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Its characters. None is one that [`pathlamp_text::is_unsafe`] holds.
    pub text: String,
    /// What it is part of.
    pub role: Role,
}

/// A diagram as rows of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDrawing {
    /// The rows from the top, at least one.
    pub rows: Vec<Vec<Run>>,
    /// The width of the widest row, in cells.
    pub width: usize,
}

/// A formula as an SVG of outlines, with its size in em.
#[derive(Debug, Clone, PartialEq)]
pub struct FormulaSvg {
    /// The SVG: outlines in `currentColor`, but for the colours the formula
    /// itself names, with no text, script or reference to anything outside.
    pub svg: String,
    pub width: f64,
    /// From the top to the bottom, [`depth`](Self::depth) included.
    pub height: f64,
    /// The part of the height that is below the baseline.
    pub depth: f64,
}

/// The size of a cell of the terminal in pixels, as the terminal says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellPixels {
    pub width: u16,
    pub height: u16,
}

/// The colour a formula is drawn in, but for the parts it names one for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ink {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// What a client's pictures are made for: one made for another is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PictureLook {
    pub cell: CellPixels,
    pub ink: Ink,
}

/// A formula as a picture of whole cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    /// A PNG of [`cols`](Self::cols) by [`rows`](Self::rows) cells, with
    /// nothing (no colour, wholly transparent) where there is no ink. Shared,
    /// so that who hands it on copies nothing.
    pub png: Arc<[u8]>,
    /// Its size in cells, at least one each way.
    pub cols: u16,
    pub rows: u16,
}

/// An image file as a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageBitmap {
    /// A PNG of [`width`](Self::width) by [`height`](Self::height) pixels,
    /// 8 bits a channel, with red, green, blue and alpha. Shared, so that who
    /// hands it on copies nothing.
    pub png: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

/// Why a diagram, a formula or an image was not drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotDrawn {
    /// A kind of diagram that is not drawn as text, or of image that is not
    /// decoded.
    Unsupported,
    /// Not a diagram or an image, one with an error in it, or a diagram with
    /// nothing to draw.
    Invalid,
    /// Over a limit on its size or on the work it takes, wider than any
    /// drawing can be, or with a line that finds no way past its nodes.
    TooLarge,
    /// It does not fit the width.
    TooNarrow {
        /// A width it does fit, more than the one asked for.
        needs: usize,
    },
    /// A formula within a line that would be too small to read at the height of
    /// a row.
    TooTall,
}

/// Draws the mermaid diagram in `source`, no wider than `width` cells.
///
/// The same input gives the same rows. A hard diagram can take longer
/// than a frame, so a client with a main loop calls this in a job.
pub fn mermaid_text(source: &str, width: usize, glyphs: Glyphs) -> Result<TextDrawing, NotDrawn> {
    if source.len() > MAX_SOURCE {
        return Err(NotDrawn::TooLarge);
    }
    mermaid::Diagram::new(source, glyphs).fitted(width)
}

/// Sets the formula `tex`, displayed (`block`) or as within a line of text.
///
/// Without the feature `pictures` every formula is
/// [`NotDrawn::Unsupported`]. A hostile one can take longer than a frame
/// and much of the stack, so a client calls this in a job.
pub fn formula_svg(tex: &str, block: bool) -> Result<FormulaSvg, NotDrawn> {
    #[cfg(feature = "pictures")]
    return formula::svg(tex, block);
    #[cfg(not(feature = "pictures"))]
    {
        let _ = (tex, block);
        Err(NotDrawn::Unsupported)
    }
}

/// Makes the picture of a formula, for cells and in the ink of `look`, no
/// wider than `cols` columns.
///
/// An em is 0.94 of the height of a cell, but 8 pixels at least and 64 at
/// most. A formula that is wider than its columns is made smaller, down to
/// half of that; below it is [`NotDrawn::TooNarrow`]. A picture with a side
/// over [`MAX_BITMAP_SIDE`] is [`NotDrawn::TooLarge`]. Without the feature
/// `pictures` every formula is [`NotDrawn::Unsupported`]. A client calls
/// this in a job.
pub fn formula_bitmap(
    set: &FormulaSvg,
    look: PictureLook,
    cols: usize,
) -> Result<Bitmap, NotDrawn> {
    #[cfg(feature = "pictures")]
    return bitmap::png(set, look, cols);
    #[cfg(not(feature = "pictures"))]
    {
        let _ = (set, look, cols);
        Err(NotDrawn::Unsupported)
    }
}

/// Makes the picture of a formula within a line of text, for cells and in the
/// ink of `look`: one row high and as many columns as its ink needs, with the
/// formula on the baseline of the line or a little above it.
///
/// The baseline is at 0.77 of the height of a cell, on a whole pixel, and an em
/// is what it is in [`formula_bitmap`]. A formula that does not fit above and
/// below the baseline stands up to an eighth of the height higher, by the fewest
/// whole pixels that give it the largest size, and is then made smaller if it
/// must be; one that would be under 0.7 of its size is
/// [`NotDrawn::TooTall`]. One wider than [`MAX_BITMAP_SIDE`] is
/// [`NotDrawn::TooLarge`]. Without the feature `pictures` every formula is
/// [`NotDrawn::Unsupported`]. A client calls this in a job.
pub fn formula_line_bitmap(set: &FormulaSvg, look: PictureLook) -> Result<Bitmap, NotDrawn> {
    #[cfg(feature = "pictures")]
    return bitmap::line_png(set, look);
    #[cfg(not(feature = "pictures"))]
    {
        let _ = (set, look);
        Err(NotDrawn::Unsupported)
    }
}

/// Decodes the image file `bytes` and makes it no larger than the pixels
/// `room`, width and height.
///
/// PNG, GIF, WebP and JPEG, told by their first bytes; of an animation the
/// first frame. `turn` is the orientation of its EXIF block, 1 to 8 (any
/// other value is 1), and is applied before the room is. The picture keeps
/// its proportions to a pixel, is never larger than the image, and has a pixel
/// at least each way. `cell` is the size of a cell of the terminal in pixels,
/// width and height: right of the picture and below it are clear pixels, up to
/// the fewest whole cells that hold it. With them no side is over
/// [`MAX_BITMAP_SIDE`]; for a cell that is larger than that every image is
/// [`NotDrawn::TooLarge`].
///
/// Another kind of file, and every file without the feature `pictures`, is
/// [`NotDrawn::Unsupported`]; a damaged one [`NotDrawn::Invalid`], as are a
/// WebP whose chunks are not in one of the usual forms and a JPEG of more than
/// 30 scans; one over [`MAX_IMAGE_BYTES`], [`MAX_IMAGE_SIDE`],
/// [`MAX_IMAGE_PIXELS`] or [`MAX_LOSSLESS_BYTES`] [`NotDrawn::TooLarge`],
/// before there is memory for it. A JPEG that is cut short still gives a
/// picture, unlike the other kinds, and that is meant: its decoder makes what
/// it can of what is there. A large image takes much longer than a frame, so a
/// client calls this in a job.
pub fn image_bitmap(
    bytes: &[u8],
    turn: u8,
    room: (u32, u32),
    cell: (u32, u32),
) -> Result<ImageBitmap, NotDrawn> {
    #[cfg(feature = "pictures")]
    return image::bitmap(bytes, turn, room, cell);
    #[cfg(not(feature = "pictures"))]
    {
        let _ = (bytes, turn, room, cell);
        Err(NotDrawn::Unsupported)
    }
}
