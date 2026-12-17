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
//! [`heights_pieces`](crate::heights_pieces) measures a range of pieces
//! alone (see [`pieces`](crate::pieces)), for a viewer that measures a
//! prefix of the document on demand: a piece
//! of a long line has its own measure, which has `first_text` only when
//! the piece starts its block, so a step to the next block does not stop
//! inside a line.
//!
//! # How a block is measured
//!
//! A `line` block of a text or source document whose source is printable
//! ASCII (one byte and one cell per character, no tab) is one line of
//! that many cells, with text unless it is empty, or, when the layout
//! wraps lines, as many rows of the width as the cells fill; a line
//! longer than [`PIECE_BYTES`](crate::PIECE_BYTES) is measured so piece
//! by piece, and a piece alone from its own bytes. That is read off the
//! source bytes, without the builder; it is the common case of a large
//! file. A piece of a cut line that is not printable ASCII is, when the
//! layout does not wrap lines, one row whose width is counted without
//! laying it out: its printable ASCII from the bytes, the stretches
//! between by their graphemes' widths, and a stretch with a tab or a
//! character sanitising replaces from the text each grapheme shows, by
//! the builder's own rule for a grapheme. With a plan of formatted data in the options
//! ([`LayoutOptions::format`]) such a line is laid out as the plan's
//! rows, so its height is counted from them instead: each row's cells
//! (indent, pieces, the space after a key's colon) over the room its
//! indent leaves (see the `format` module). Every other block is laid
//! out by the block builder, as the layout does, and only its lines'
//! counts and widths are kept: the runs, the units and the position map
//! are dropped with the builder.

use std::ops::Range;

use crate::builder::shown;
use crate::{
    BlockId, Glyphs, LayoutOptions, Line, PIECE_BYTES, build_block, fallback, format, line_width,
    pieces,
};
use pathlamp_model::{BlockKind, Document};
use pathlamp_text::{graphemes, is_printable_ascii, row_width, width_of};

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
    Heights {
        blocks: heights_range(document, width, options, glyphs, 0..document.blocks.len()),
    }
}

/// Measures the top-level `blocks` and keeps every other top-level
/// block's measure from `previous`, by position (see
/// [`crate::layout_blocks`]). A block in neither is measured as having
/// no lines.
pub fn heights_blocks(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    previous: Option<&Heights>,
    blocks: &[BlockId],
) -> Heights {
    let wanted: std::collections::HashSet<&str> = blocks.iter().map(String::as_str).collect();
    let blocks = document
        .blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            if wanted.contains(block.id.as_str()) {
                measure(document, index, width, options, glyphs)
            } else {
                previous
                    .and_then(|previous| previous.blocks.get(index))
                    .cloned()
                    .unwrap_or_default()
            }
        })
        .collect();
    Heights { blocks }
}

/// Measures the top-level blocks of `range` (indices into the
/// document's blocks, cut at the last), in order.
fn heights_range(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
) -> Vec<BlockHeight> {
    let count = document.blocks.len();
    (range.start.min(count)..range.end.min(count))
        .map(|index| measure(document, index, width, options, glyphs))
        .collect()
}

/// The measure of the top-level block at `index`.
pub(crate) fn measure(
    document: &Document,
    index: usize,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> BlockHeight {
    let block = &document.blocks[index];
    if let Some(plan) = &options.format
        && fallback::is_formatted(block)
    {
        let text = document.text.text();
        if let Some(measured) = format::measure(plan, text, block, width, options.wrap_lines) {
            return measured;
        }
    } else if let Some(cells) = plain_line(document, index) {
        // A printable ASCII line is cut at every multiple of
        // `PIECE_BYTES`, each piece rows of its own.
        if pieces::is_source_line(block, options) && cells > PIECE_BYTES {
            let rest = cells % PIECE_BYTES;
            let whole = std::iter::repeat_n(PIECE_BYTES, cells / PIECE_BYTES);
            let lengths = whole.chain((rest > 0).then_some(rest));
            return plain_measure(lengths, width, options);
        }
        return plain_measure(std::iter::once(cells), width, options);
    }
    let b = build_block(document, index, width, options, glyphs);
    summarise(&b.lines, options)
}

/// The measure of printable ASCII pieces of a line of `cells` each (a
/// line of one piece being one of them), laid out in turn: one line per
/// piece, or, when the layout wraps lines, as many rows of the width as
/// its cells fill. With text unless the line is empty.
pub(crate) fn plain_measure(
    cells: impl Iterator<Item = usize>,
    width: usize,
    options: &LayoutOptions,
) -> BlockHeight {
    let room = if options.wrap_lines {
        width.max(1)
    } else {
        usize::MAX
    };
    let mut measured = BlockHeight::default();
    for cells in cells {
        measured.height += cells.div_ceil(room).max(1);
        measured.widest = measured.widest.max(cells.min(room));
        if cells > 0 {
            measured.first_text = Some(0);
        }
    }
    measured
}

/// The cells of the top-level block at `index` when it is a source line
/// laid out as its source text (no spacing above it, see
/// [`crate::spacing`]) that is printable ASCII: one line of one cell per
/// byte. `None` for any other block.
fn plain_line(document: &Document, index: usize) -> Option<usize> {
    let block = &document.blocks[index];
    let plain = block.kind == BlockKind::Line
        && block.children.is_empty()
        && block.rows.is_empty()
        && (block.spans.is_empty() || fallback::is_token_line(block));
    if !plain {
        return None;
    }
    plain_cells(
        document
            .text
            .text()
            .get(block.source.start.offset..block.source.end.offset)?,
    )
}

/// The cells of `source` when it is printable ASCII, one per byte.
pub(crate) fn plain_cells(source: &str) -> Option<usize> {
    is_printable_ascii(source).then_some(source.len())
}

/// The measure of `text`, a piece of a cut line, laid out as one row
/// (the layout does not wrap lines), counted without laying it out: one
/// line, with text unless the piece is empty (every grapheme shows as
/// something), as wide as the row the builder shows. The width is
/// counted from the bytes ([`row_width`]): printable ASCII one cell a
/// byte, the stretches between as their graphemes are wide, and only a
/// stretch with a tab or a character sanitising replaces by the
/// builder's rule for each grapheme ([`shown`]).
pub(crate) fn chopped_measure(text: &str, options: &LayoutOptions) -> BlockHeight {
    let mut last = String::new();
    // The row of the stretch, as the builder shows it, measured as one:
    // a tab shown as spaces may join a mark before it, and then the row
    // is narrower than the widths the builder adds.
    let mut row = String::new();
    // What the builder's columns are ahead of the row measured so far.
    let mut ahead = 0usize;
    let widest = row_width(text, options.width, &mut |stretch, col, before| {
        last.clear();
        last.push_str(before);
        row.clear();
        let col = col + ahead;
        let added = graphemes(stretch).fold(0, |added, g| {
            let (shows, width) = shown(g, col + added, &mut last, options);
            row.push_str(&shows);
            added + width
        });
        let measured = width_of(&row, options.width);
        ahead += added.saturating_sub(measured);
        measured
    });
    BlockHeight {
        height: 1,
        first_text: (!text.is_empty()).then_some(0),
        heading_starts: Vec::new(),
        widest,
    }
}

/// The measure of a top-level block's laid-out `lines`.
pub(crate) fn summarise(lines: &[Line], options: &LayoutOptions) -> BlockHeight {
    let blank = |line: &Line| line.runs.iter().all(|run| run.text.is_empty());
    let mut measured = BlockHeight {
        height: lines.len(),
        ..BlockHeight::default()
    };
    let mut previous: Option<&str> = None;
    for (index, line) in lines.iter().enumerate() {
        measured.widest = measured.widest.max(line_width(line, options));
        if blank(line) {
            continue;
        }
        measured.first_text.get_or_insert(index);
        let starts = previous != Some(line.block.as_str());
        previous = Some(line.block.as_str());
        if starts
            && line
                .runs
                .iter()
                .any(|run| run.class.starts_with("heading."))
        {
            measured.heading_starts.push(index);
        }
    }
    measured
}
