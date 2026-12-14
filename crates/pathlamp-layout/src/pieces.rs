//! Pieces: the top-level blocks of a document, with a long source line
//! cut into pieces of about [`PIECE_BYTES`] bytes that are laid out
//! and measured one at a time (release 2, long-line-pieces).
//!
//! Stub of the red step: every block is one piece, and the functions
//! lay out and measure whole blocks.

use std::ops::Range;

use pathlamp_model::Document;
use pathlamp_text::Pos;

use crate::{BlockHeight, Glyphs, Layout, LayoutOptions, heights_range, layout_window};

/// The bytes after which a long line is cut: piece `k` of a line starts
/// at the first grapheme boundary at or after `k * PIECE_BYTES` bytes
/// into it.
pub const PIECE_BYTES: usize = 16 * 1024;

/// One piece of a document's top-level blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The index of its top-level block in the document's blocks.
    pub block: usize,
    /// The bytes of the document's text it lays out: the block's
    /// source, or a part of it for a cut block.
    pub bytes: Range<usize>,
    /// The position of its first byte, as the store's `offset_to_pos`
    /// gives it: its source line and the column of its start.
    pub start: Pos,
    /// Whether it starts its block.
    pub first: bool,
}

/// The piece table of a document; see [`pieces`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pieces {
    count: usize,
}

/// The pieces of `document`'s top-level blocks, in order, when laid out
/// with `options`.
pub fn pieces(document: &Document, _options: &LayoutOptions) -> Pieces {
    Pieces {
        count: document.blocks.len(),
    }
}

impl Pieces {
    /// The number of pieces.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether there are no pieces (the document has no blocks).
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Piece `index` of `document`, the document the table was made of;
    /// `None` past the last.
    pub fn piece(&self, document: &Document, index: usize) -> Option<Piece> {
        let block = document.blocks.get(index).filter(|_| index < self.count)?;
        Some(Piece {
            block: index,
            bytes: block.source.start.offset..block.source.end.offset,
            start: block.source.start,
            first: true,
        })
    }

    /// The indices of the pieces of the top-level block `block`.
    pub fn of_block(&self, block: usize) -> Range<usize> {
        block..block + 1
    }

    /// The piece of source offset `offset`: the last piece that starts
    /// at or before it, 0 when none does.
    pub fn of_offset(&self, document: &Document, offset: usize) -> usize {
        document
            .blocks
            .partition_point(|block| block.source.start.offset <= offset)
            .saturating_sub(1)
    }
}

/// Lay out the pieces `range` (indices into `pieces`, cut at the last)
/// as [`layout_window`] lays out a range of blocks, reusing the pieces
/// of `previous`, a layout this function made of the pieces
/// `previous.1`.
pub fn layout_pieces(
    document: &Document,
    _pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
    previous: Option<(&Layout, Range<usize>)>,
) -> Layout {
    layout_window(document, width, options, glyphs, range, previous)
}

/// Measure the pieces `range` (indices into `pieces`, cut at the last),
/// one [`BlockHeight`] per piece, as [`heights_range`] measures blocks.
pub fn heights_pieces(
    document: &Document,
    _pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
) -> Vec<BlockHeight> {
    heights_range(document, width, options, glyphs, range)
}
