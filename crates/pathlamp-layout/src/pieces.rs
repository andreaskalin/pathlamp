//! Pieces: the top-level blocks of a document, with a long source line
//! cut into pieces of about [`PIECE_BYTES`] bytes that are laid out
//! and measured one at a time (P98).
//!
//! # Which blocks are cut
//!
//! A `line` block that is laid out as its source text (a text or source
//! document's line: not a directory entry, not a line of `text` spans,
//! and not formatted, which is why [`pieces`] takes the options) and
//! whose source is longer than [`PIECE_BYTES`] is several pieces. Every
//! other block is one piece, the whole block, laid out and measured as
//! before. Only the cut blocks are stored, so the table of a file of a
//! million short lines is small.
//!
//! # Where a line is cut
//!
//! Piece `k` of a line starts at the first grapheme boundary at or
//! after `k * PIECE_BYTES` bytes into it. Two printable ASCII bytes side
//! by side are always a boundary, which needs no scan; otherwise the
//! boundary is found from the text near the mark
//! ([`pathlamp_text::grapheme_boundary_at_or_after`]), and the graphemes
//! are walked from the start of the piece before only when a rule needs
//! more context than that (a long run of regional indicators, say). A
//! piece is never empty, so a grapheme that spans several multiples of
//! `PIECE_BYTES` starts one piece only, and the pieces of a block cover
//! its source exactly. The column of each piece's start is counted once,
//! when the table is made.
//!
//! # Laying out a piece
//!
//! A piece of a cut line is laid out as a line of its text alone, from
//! the column of its start: hard-wrapped on its own when the layout
//! wraps lines (a short row at each seam, a tab after a cut counting its
//! stop from the cut), one row when it does not. Its rows have the
//! block's id. The whole-block functions ([`crate::layout`],
//! [`crate::heights`] and the others) lay a cut block out as all its
//! pieces in order, so their rows are those of [`layout_pieces`] over
//! every piece.

use std::collections::HashMap;
use std::ops::Range;

use pathlamp_model::{Block, Document};
use pathlamp_text::{Pos, grapheme_boundary_at_or_after};

use crate::builder::Builder;
use crate::heights::{
    chopped_measure, measure, plain_cells, plain_measure, summarise, wrapped_measure,
};
use crate::{
    BlockHeight, Glyphs, Layout, LayoutOptions, PositionMap, build_block, fallback, spacing,
    top_level,
};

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

/// A cut block of the table: its pieces' starts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cut {
    /// The index of the block in the document's blocks.
    block: usize,
    /// The index of its first piece in the table.
    first: usize,
    /// The offset and the column of the start of each of its pieces.
    starts: Vec<(usize, usize)>,
}

impl Cut {
    /// The pieces before this block's that are not the first of theirs.
    fn extra_before(&self) -> usize {
        self.first - self.block
    }

    /// The pieces up to the end of this block's that are not the first
    /// of theirs.
    fn extra_through(&self) -> usize {
        self.extra_before() + self.starts.len() - 1
    }
}

/// The piece table of a document; see [`pieces`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pieces {
    /// The number of top-level blocks.
    blocks: usize,
    /// The cut blocks, in order.
    cuts: Vec<Cut>,
}

/// The pieces of `document`'s top-level blocks, in order, when laid out
/// with `options`. One pass over each cut line.
pub fn pieces(document: &Document, options: &LayoutOptions) -> Pieces {
    let text = document.text.text();
    let mut cuts = Vec::new();
    let mut extra = 0;
    for (index, block) in document.blocks.iter().enumerate() {
        if !is_cut(block, options) {
            continue;
        }
        let (start, end) = (block.source.start.offset, block.source.end.offset);
        let mut col = block.source.start.col;
        let mut from = start;
        let starts: Vec<(usize, usize)> = cut_starts(&text[start..end])
            .into_iter()
            .map(|at| {
                let at = start + at;
                col += text[from..at].chars().count();
                from = at;
                (at, col)
            })
            .collect();
        let added = starts.len() - 1;
        cuts.push(Cut {
            block: index,
            first: index + extra,
            starts,
        });
        extra += added;
    }
    Pieces {
        blocks: document.blocks.len(),
        cuts,
    }
}

/// The pieces of `document` laid out at `width` with `options` and
/// `glyphs`, tables cut between their rows too.
pub fn pieces_with_tables(
    document: &Document,
    _width: usize,
    options: &LayoutOptions,
    _glyphs: Glyphs,
) -> Pieces {
    pieces(document, options)
}

/// Whether `block` is laid out as its source text with `options`, a
/// line that is cut when it is longer than [`PIECE_BYTES`].
pub(crate) fn is_source_line(block: &Block, options: &LayoutOptions) -> bool {
    options.format.is_none() && fallback::is_formatted(block)
}

/// Whether `block` is cut into several pieces with `options`.
fn is_cut(block: &Block, options: &LayoutOptions) -> bool {
    is_source_line(block, options)
        && block.source.end.offset - block.source.start.offset > PIECE_BYTES
}

/// The starts of the pieces of a line of text `line`, as offsets into
/// it: 0, and the first grapheme boundary at or after every multiple
/// of [`PIECE_BYTES`] that is not the end of the line nor the start of
/// the piece before.
pub(crate) fn cut_starts(line: &str) -> Vec<usize> {
    let bytes = line.as_bytes();
    let printable = |at: usize| matches!(bytes[at], b' '..=b'~');
    let mut starts = vec![0];
    let mut mark = PIECE_BYTES;
    while mark < line.len() {
        let last = *starts.last().expect("a first piece");
        if mark > last {
            let at = if printable(mark - 1) && printable(mark) {
                mark
            } else {
                grapheme_boundary_at_or_after(line, last, mark)
            };
            if at < line.len() && at > last {
                starts.push(at);
            }
        }
        mark += PIECE_BYTES;
    }
    starts
}

impl Pieces {
    /// The number of pieces.
    pub fn len(&self) -> usize {
        self.blocks + self.cuts.last().map_or(0, Cut::extra_through)
    }

    /// Whether there are no pieces (the document has no blocks).
    pub fn is_empty(&self) -> bool {
        self.blocks == 0
    }

    /// Piece `index` of `document`, the document the table was made of;
    /// `None` past the last.
    pub fn piece(&self, document: &Document, index: usize) -> Option<Piece> {
        if index >= self.len() {
            return None;
        }
        let c = self.cuts.partition_point(|cut| cut.first <= index);
        let (block, k) = match c.checked_sub(1).map(|c| &self.cuts[c]) {
            Some(cut) if index < cut.first + cut.starts.len() => (cut.block, index - cut.first),
            Some(cut) => (index - cut.extra_through(), 0),
            None => (index, 0),
        };
        let source = document.blocks.get(block)?.source;
        let Some(cut) = self.cut(block) else {
            return Some(Piece {
                block,
                bytes: source.start.offset..source.end.offset,
                start: source.start,
                first: true,
            });
        };
        let (offset, col) = cut.starts[k];
        let end = cut
            .starts
            .get(k + 1)
            .map_or(source.end.offset, |&(next, _)| next);
        Some(Piece {
            block,
            bytes: offset..end,
            start: Pos {
                offset,
                line: source.start.line,
                col,
            },
            first: k == 0,
        })
    }

    /// The indices of the pieces of the top-level block `block`.
    pub fn of_block(&self, block: usize) -> Range<usize> {
        let c = self.cuts.partition_point(|cut| cut.block < block);
        match self.cuts.get(c) {
            Some(cut) if cut.block == block => cut.first..cut.first + cut.starts.len(),
            _ => {
                let extra = c.checked_sub(1).map_or(0, |c| self.cuts[c].extra_through());
                block + extra..block + extra + 1
            }
        }
    }

    /// The piece of source offset `offset`: the last piece that starts
    /// at or before it, 0 when none does.
    pub fn of_offset(&self, document: &Document, offset: usize) -> usize {
        let block = document
            .blocks
            .partition_point(|block| block.source.start.offset <= offset)
            .saturating_sub(1);
        self.in_block(block, offset)
    }

    /// The piece of the top-level block `block` that holds `offset`:
    /// the last of its pieces that starts at or before it, its first
    /// when none does.
    fn in_block(&self, block: usize, offset: usize) -> usize {
        let first = self.of_block(block).start;
        self.cut(block).map_or(first, |cut| {
            first
                + cut
                    .starts
                    .partition_point(|&(start, _)| start <= offset)
                    .saturating_sub(1)
        })
    }

    /// The cut block `block`, if it is cut.
    fn cut(&self, block: usize) -> Option<&Cut> {
        let c = self.cuts.partition_point(|cut| cut.block < block);
        self.cuts.get(c).filter(|cut| cut.block == block)
    }
}

/// The pieces of `range` (cut at the last) of `pieces`.
fn pieces_of(
    document: &Document,
    pieces: &Pieces,
    range: Range<usize>,
) -> impl Iterator<Item = (usize, Piece)> {
    let count = pieces.len();
    (range.start.min(count)..range.end.min(count))
        .filter_map(move |index| pieces.piece(document, index).map(|piece| (index, piece)))
}

/// Whether `piece` is the whole of its block.
fn whole(document: &Document, piece: &Piece) -> bool {
    let source = document.blocks[piece.block].source;
    piece.first && piece.bytes == (source.start.offset..source.end.offset)
}

/// A builder holding the rows of `piece`, a piece of a cut line, as the
/// full layout lays them out: the spacing above the block for its first
/// piece, then its source text from the column of its start.
fn build_piece<'a>(
    document: &'a Document,
    piece: &Piece,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Builder<'a> {
    let block = &document.blocks[piece.block];
    let mut b = Builder::new(&document.text, options.clone(), width);
    b.set_glyphs(glyphs);
    if piece.first {
        let gap = spacing::blank_lines_above(&block.kind, piece.block);
        let previous = piece.block.checked_sub(1).map(|i| &document.blocks[i]);
        spacing::blank_lines(&mut b, &block.id, previous, block, gap);
    }
    b.set_position(piece.start);
    fallback::source_piece(&mut b, document.text.text(), block, piece.bytes.clone());
    b
}

/// Lay out the pieces `range` (indices into `pieces`, cut at the last):
/// the lines of those pieces only, as the full layout has them. With
/// `previous`, a layout this function made of the pieces
/// `previous.1` from the same document text, width, options and glyph
/// set, the pieces of both ranges are reused from it, by their block
/// and their bytes, and only the others are laid out.
pub fn layout_pieces(
    document: &Document,
    pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
    previous: Option<(&Layout, Range<usize>)>,
) -> Layout {
    let (previous, kept) = previous.map_or((None, 0..0), |(layout, kept)| (Some(layout), kept));
    let reusable = previous.map_or_else(HashMap::new, |prev| {
        lines_by_piece(document, pieces, prev, kept.clone())
    });
    let mut layout = Layout::default();
    let mut units = Vec::new();
    for (index, piece) in pieces_of(document, pieces, range) {
        if kept.contains(&index)
            && let Some(prev) = previous
        {
            let block = &document.blocks[piece.block].id;
            for &i in reusable.get(&index).into_iter().flatten() {
                layout.lines.push(prev.lines[i].clone());
                units.push(prev.map.line(i).to_vec());
            }
            if piece.first {
                let own = |id: &str| top_level(id) == block;
                layout
                    .tables
                    .extend(prev.tables.iter().filter(|t| own(&t.block)).cloned());
                layout
                    .code_blocks
                    .extend(prev.code_blocks.iter().filter(|c| own(&c.block)).cloned());
            }
            continue;
        }
        let mut b = if whole(document, &piece) {
            build_block(document, piece.block, width, options, glyphs)
        } else {
            build_piece(document, &piece, width, options, glyphs)
        };
        layout.lines.append(&mut b.lines);
        units.append(&mut b.units);
        layout.tables.append(&mut b.tables);
        layout.code_blocks.append(&mut b.code_blocks);
    }
    layout.map = PositionMap::new(units);
    layout
}

/// The lines of `previous`, a layout of the pieces `kept`, by the index
/// of the piece they belong to: their top-level block, and the piece of
/// it their source starts in.
fn lines_by_piece(
    document: &Document,
    pieces: &Pieces,
    previous: &Layout,
    kept: Range<usize>,
) -> HashMap<usize, Vec<usize>> {
    let blocks: HashMap<&str, usize> = pieces_of(document, pieces, kept)
        .map(|(_, piece)| (document.blocks[piece.block].id.as_str(), piece.block))
        .collect();
    let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, line) in previous.lines.iter().enumerate() {
        if let Some(&block) = blocks.get(top_level(&line.block)) {
            let piece = pieces.in_block(block, line.source.start.offset);
            out.entry(piece).or_default().push(i);
        }
    }
    out
}

/// Measure the pieces `range` (indices into `pieces`, cut at the last),
/// one [`BlockHeight`] per piece, as [`heights`](crate::heights)
/// measures blocks. A piece of a
/// cut line that does not start it has no `first_text`: a step to the
/// next block does not stop inside a line.
pub fn heights_pieces(
    document: &Document,
    pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
) -> Vec<BlockHeight> {
    pieces_of(document, pieces, range)
        .map(|(_, piece)| {
            if whole(document, &piece) {
                return measure(document, piece.block, width, options, glyphs);
            }
            let text = &document.text.text()[piece.bytes.clone()];
            let mut measured = match plain_cells(text) {
                Some(cells) => plain_measure(std::iter::once(cells), width, options),
                None if !options.wrap_lines => chopped_measure(text, options),
                None => wrapped_measure(text, width, options).unwrap_or_else(|| {
                    let b = build_piece(document, &piece, width, options, glyphs);
                    summarise(&b.lines, options)
                }),
            };
            if !piece.first {
                measured.first_text = None;
            }
            measured
        })
        .collect()
}

/// Measure the pieces `range` from `layout`, the layout
/// [`layout_pieces`] made of them: what [`heights_pieces`] gives, read
/// off the lines instead of laying them out again.
pub fn measure_laid_out(
    document: &Document,
    pieces: &Pieces,
    options: &LayoutOptions,
    layout: &Layout,
    range: Range<usize>,
) -> Vec<BlockHeight> {
    let lines = lines_by_piece(document, pieces, layout, range.clone());
    pieces_of(document, pieces, range)
        .map(|(index, piece)| {
            // A piece's lines follow one another.
            let own = lines.get(&index).and_then(|own| {
                let (first, last) = (own.first()?, own.last()?);
                Some(&layout.lines[*first..=*last])
            });
            let mut measured = summarise(own.unwrap_or_default(), options);
            if !piece.first {
                measured.first_text = None;
            }
            measured
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pathlamp_text::{AmbiguousWidth, TextStore, WidthOptions};
    use proptest::prelude::*;

    #[test]
    fn a_line_of_piece_bytes_or_less_has_one_start() {
        assert_eq!(cut_starts(""), [0]);
        assert_eq!(cut_starts(&"a".repeat(PIECE_BYTES)), [0]);
    }

    #[test]
    fn a_line_of_a_whole_number_of_pieces_has_no_start_at_its_end() {
        assert_eq!(cut_starts(&"a".repeat(2 * PIECE_BYTES)), [0, PIECE_BYTES]);
    }

    #[test]
    fn a_cut_before_a_combining_mark_moves_past_it() {
        let line = format!("{}e\u{301}{}", "a".repeat(PIECE_BYTES - 1), "b".repeat(9));
        assert_eq!(cut_starts(&line), [0, PIECE_BYTES + 2]);
    }

    /// The heights of every piece of `line`, one line of a text
    /// document, wrapped at `width`: as measured, and as read off their
    /// layout.
    fn measured_and_laid_out(
        line: &str,
        width: usize,
        options: &LayoutOptions,
    ) -> (Vec<BlockHeight>, Vec<BlockHeight>) {
        let d = Document::from_text("t.txt", TextStore::from_bytes(line.as_bytes()));
        let table = pieces(&d, options);
        let all = 0..table.len();
        let glyphs = Glyphs::Unicode;
        let layout = layout_pieces(&d, &table, width, options, glyphs, all.clone(), None);
        (
            heights_pieces(&d, &table, width, options, glyphs, all.clone()),
            measure_laid_out(&d, &table, options, &layout, all),
        )
    }

    fn wrapped(tab_width: usize, wide: bool) -> LayoutOptions {
        LayoutOptions {
            tab_width,
            wrap_lines: true,
            width: WidthOptions {
                ambiguous: if wide {
                    AmbiguousWidth::Wide
                } else {
                    AmbiguousWidth::Narrow
                },
            },
            ..LayoutOptions::default()
        }
    }

    /// A line of several pieces, each cut after a grapheme that is not
    /// ASCII: a combining mark that the cut moves past, a wide
    /// character, a tab, an ambiguous character, a flag.
    #[test]
    fn the_pieces_of_a_line_cut_beside_text_that_is_not_ascii_measure_as_laid_out() {
        let around = [
            "e\u{301}\u{301}",
            "\u{6f22}\u{5b57}",
            "\t\t",
            "\u{b1}\u{3b1}",
            "\u{1f1f8}\u{1f1ea}",
            "\u{301}x",
        ];
        let mut line = String::new();
        for (k, at) in around.iter().enumerate() {
            let filler = if k % 2 == 0 { "a" } else { "\u{e9}" };
            while line.len() + filler.len() < (k + 1) * PIECE_BYTES - 1 {
                line.push_str(filler);
            }
            line.push_str(at);
        }
        line.push_str("tail");
        for (width, tab_width, wide) in [(1, 4, false), (7, 8, true), (80, 3, false)] {
            let options = wrapped(tab_width, wide);
            let (measured, laid_out) = measured_and_laid_out(&line, width, &options);
            assert!(measured.len() > around.len(), "{} pieces", measured.len());
            assert_eq!(measured, laid_out, "at {width}");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        /// A line of many pieces, of wide characters, combining marks
        /// (alone too), tabs and ambiguous characters, measures piece by
        /// piece as it is laid out.
        #[test]
        fn the_pieces_of_a_long_line_that_is_not_ascii_measure_as_laid_out(
            atoms in prop::collection::vec(prop_oneof![
                Just("abc "), Just("\t"), Just("\u{6f22}"), Just("\u{1f600}"),
                Just("e\u{301}"), Just("\u{301}"), Just("\u{b1}"), Just("\u{e9}"),
                Just(" "), Just("x"),
            ], 1..30),
            width in 1usize..=120,
            tab_width in 0usize..9,
            wide in any::<bool>(),
        ) {
            // A letter in each, so that the line is many graphemes.
            let unit = format!("{}x", atoms.concat());
            let line = unit.repeat((3 * PIECE_BYTES).div_ceil(unit.len()) + 1);
            let (measured, laid_out) =
                measured_and_laid_out(&line, width, &wrapped(tab_width, wide));
            prop_assert!(measured.len() > 3);
            prop_assert_eq!(measured, laid_out);
        }
    }
}
