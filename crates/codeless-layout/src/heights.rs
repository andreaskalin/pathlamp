//! The height pass: what a viewer needs to know of every top-level
//! block at a width without laying the document out, so that it can
//! lay out only a window of blocks and still count layout lines over
//! the whole document.
//!
//! [`heights`] takes [`layout`](crate::layout)'s arguments and walks the
//! document as it does, but keeps no runs, units or styles. For each
//! top-level block it reports what the full layout would give that
//! block's lines (the blank spacing lines above a block are the
//! block's, as in the layout): their number, the first of them with
//! text, those where a heading starts at any depth, and the widest.
//! [`heights_blocks`] measures a set of blocks again and keeps the
//! others from a previous result, as
//! [`layout_blocks`](crate::layout_blocks) does.

use codeless_model::Document;

use crate::{BlockId, Glyphs, LayoutOptions};

/// What the height pass measures of one top-level block. Line indices
/// count from the block's first layout line, 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockHeight {
    /// The block's layout lines, blank spacing above it included.
    pub height: usize,
    /// The first of its lines with text (a line whose runs are not all
    /// empty); `None` when every line is blank.
    pub first_text: Option<usize>,
    /// The lines with text where a heading starts, at any depth: the
    /// first line with text of each run of lines of one block whose runs
    /// have a `heading.*` class.
    pub heading_starts: Vec<usize>,
    /// The widest of its lines in cells, as the layout's width options
    /// count them; 0 without lines.
    pub widest: usize,
}

/// The height pass over a document: one [`BlockHeight`] per top-level
/// block, in document order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heights {
    pub blocks: Vec<BlockHeight>,
}

/// Measures every top-level block of `document` as [`crate::layout`]
/// would lay it out with the same arguments.
pub fn heights(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Heights {
    let _ = (document, width, options, glyphs);
    Heights::default()
}

/// Measures the top-level `blocks` and keeps every other top-level
/// block's measure from `previous`, by position (see
/// [`crate::layout_blocks`]).
pub fn heights_blocks(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    previous: Option<&Heights>,
    blocks: &[BlockId],
) -> Heights {
    let _ = (document, width, options, glyphs, previous, blocks);
    Heights::default()
}
