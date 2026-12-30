//! Pieces: the top-level blocks of a document, with a long source line
//! cut into pieces of about [`PIECE_BYTES`] bytes, and a long table into
//! some rows each, that are laid out and measured one at a time (P98).
//!
//! # Which blocks are cut
//!
//! A `line` block that is laid out as its source text (a text or source
//! document's line: not a directory entry, not a line of `text` spans,
//! and not formatted, which is why [`pieces_with_tables`] takes the options) and
//! whose source is longer than [`PIECE_BYTES`] is several pieces. So is a
//! table of more than 512 cells or [`PIECE_BYTES`] of source, but not in
//! a list or a quote, which is one block. Every other block is one piece, the
//! whole block, laid out and measured as before. Only the cut blocks are
//! stored, so the table of a file of a million short lines is small.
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
//! # Where a table is cut
//!
//! Between its rows: a piece is as many of them, up to 512, as fit in 512
//! cells and [`PIECE_BYTES`] of source, but at least one, and the first has the
//! header with its divider. It starts at the text of its first row. A row
//! without text has no place of its own but the end of the row before, so
//! that several pieces may start at one offset; a line belongs to the
//! piece of its [`Line::row`](crate::Line::row).
//!
//! The columns are as wide as the whole table asks for: it is measured and
//! planned once (see the `table` module), when the pieces are made, and
//! the plan is kept with them. It is good for one width, the options
//! that tables are laid out by and the pictures in its cells, and those
//! pieces for no other; whether lines are wrapped is not among them.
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
//!
//! A piece of a table is its rows as the plan has them. Every layout with
//! a part of a table has its entry ([`Layout::tables`]), once.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use pathlamp_model::{Block, BlockKind, Document, DocumentKind};
use pathlamp_text::{Pos, WidthOptions, grapheme_boundary_at_or_after};

use crate::builder::Builder;
use crate::heights::{
    chopped_measure, measure, measure_rows, plain_cells, plain_measure, summarise, wrapped_measure,
};
use crate::table::{self, Planned};
use crate::{
    BlockHeight, BlockId, BlockMode, Drawings, Glyphs, Layout, LayoutOptions, Line, PositionMap,
    block_builder, build_block, drawings_in, fallback, piece_builder, spacing, top_level,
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

/// The row a piece of a table that is cut starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstRow {
    /// Its index in the table's rows, the header being 0.
    pub row: usize,
    /// The last row up to it, itself included, that has text; `None` when none
    /// has. The piece starts where the text of that row does, or at its end if
    /// it is a row above.
    pub text: Option<usize>,
}

/// A block that is cut: where its pieces start, two or more.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cut {
    /// The index of the block in the document's blocks.
    block: usize,
    /// The index of its first piece among all.
    first: usize,
    /// The start of each of its pieces.
    starts: Vec<Pos>,
    /// For a table, its rows.
    rows: Option<Rows>,
}

/// The rows of a table that is cut.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rows {
    /// The first row of each piece.
    firsts: Vec<FirstRow>,
    /// Where the source of the first row of each starts, see
    /// [`table::PieceStart::at`].
    ats: Vec<usize>,
    /// What each is laid out by.
    planned: Planned,
}

impl Rows {
    /// The rows of piece `k` of the table `block`.
    fn of_piece(&self, block: &Block, k: usize) -> Range<usize> {
        let end = self.firsts.get(k + 1).map(|first| first.row);
        self.firsts[k].row..end.unwrap_or(block.rows.len())
    }

    /// Which of the table's pieces has row `row`.
    fn piece_of(&self, row: usize) -> usize {
        let after = self.firsts.partition_point(|first| first.row <= row);
        after.saturating_sub(1)
    }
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

    /// Which of its pieces has `line`, a line of the block: that of the row
    /// it shows, or the last that starts at or before its source. A line
    /// above a table is of the first.
    fn of_line(&self, line: &Line) -> usize {
        match &self.rows {
            Some(rows) => rows.piece_of(line.row.unwrap_or(0)),
            None => self.after(line.source.start.offset).saturating_sub(1),
        }
    }

    /// How many of its pieces start at or before `offset`.
    fn after(&self, offset: usize) -> usize {
        self.starts.partition_point(|start| start.offset <= offset)
    }
}

/// The width and the options that the tables of [`Pieces`] are planned for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MadeFor {
    columns: usize,
    glyphs: Glyphs,
    tab_width: usize,
    width: WidthOptions,
    join_lines: bool,
    block_modes: BTreeMap<BlockId, BlockMode>,
    /// The drawings of each table that is cut: no column is narrower than a
    /// picture in it.
    drawings: Vec<(BlockId, Drawings)>,
}

impl MadeFor {
    /// What the tables `ids` are planned for.
    fn of<'i>(
        columns: usize,
        options: &LayoutOptions,
        glyphs: Glyphs,
        ids: impl Iterator<Item = &'i BlockId>,
    ) -> Self {
        let copied = |id: &BlockId| {
            let drawings = drawings_in(id, options);
            drawings.map(|(id, on)| (id.clone(), on.clone())).collect()
        };
        MadeFor {
            columns,
            glyphs,
            tab_width: options.tab_width,
            width: options.width,
            join_lines: options.join_lines,
            block_modes: options.block_modes.clone(),
            drawings: ids.map(|id| (id.clone(), copied(id))).collect(),
        }
    }

    /// Whether the tables would be planned the same for these. It copies
    /// nothing: it is asked at every layout.
    fn is_for(&self, columns: usize, options: &LayoutOptions, glyphs: Glyphs) -> bool {
        let MadeFor {
            columns: for_columns,
            glyphs: for_glyphs,
            tab_width,
            width,
            join_lines,
            block_modes,
            drawings,
        } = self;
        let mut drawings = drawings.iter();
        *for_columns == columns
            && *for_glyphs == glyphs
            && *tab_width == options.tab_width
            && *width == options.width
            && *join_lines == options.join_lines
            && *block_modes == options.block_modes
            && drawings.all(|(id, had)| had.iter().eq(drawings_in(id, options)))
    }
}

/// The pieces of a document; see [`pieces_with_tables`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pieces {
    /// The number of top-level blocks.
    blocks: usize,
    /// The cut blocks, in order.
    cuts: Vec<Cut>,
    /// What they can be laid out with alone, when a table is cut.
    made_for: Option<MadeFor>,
}

/// The pieces of `document`'s top-level blocks, in order, when laid out at
/// `width` with `options` and `glyphs`, in one pass over each cut line. They
/// hold how each table that is cut is laid out, found in one pass over its
/// cells, and are then for that width and those options: [`layout_pieces`]
/// and [`heights_pieces`] panic in a debug build when they get them with
/// another width, other glyphs, or options of which the tab width, the width
/// of ambiguous characters, the joining of lines, a block's mode or a drawing
/// in such a table is another.
pub fn pieces_with_tables(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Pieces {
    let text = document.text.text();
    let cut = cut_blocks(document, |index, block| {
        if !matches!(block.kind, BlockKind::Table { .. }) {
            return Some((cut_line(text, block, options)?, None));
        }
        let delimited = document.kind == DocumentKind::Table;
        let starts = table::piece_starts(text, delimited, block);
        if starts.len() < 2 {
            return None;
        }
        let b = block_builder(document, index, width, options, glyphs);
        let planned = Planned::of(&b, text, block)?;
        let firsts = starts.iter().map(|start| start.row).collect();
        let ats = starts.iter().map(|start| start.at).collect();
        let pos = |at| {
            document
                .text
                .offset_to_pos(at)
                .unwrap_or(block.source.start)
        };
        let starts = starts.into_iter().map(|start| pos(start.offset)).collect();
        let rows = Rows {
            firsts,
            ats,
            planned,
        };
        Some((starts, Some(rows)))
    });
    let tables = cut.cuts.iter().filter(|cut| cut.rows.is_some());
    let mut tables = tables.map(|cut| &document.blocks[cut.block].id).peekable();
    let has_tables = tables.peek().is_some();
    Pieces {
        made_for: has_tables.then(|| MadeFor::of(width, options, glyphs, tables)),
        ..cut
    }
}

/// The pieces of `document` when `cut` says where a block is cut, if it is,
/// and for a table the rows.
fn cut_blocks(
    document: &Document,
    cut: impl Fn(usize, &Block) -> Option<(Vec<Pos>, Option<Rows>)>,
) -> Pieces {
    let mut cuts = Vec::new();
    let mut extra = 0;
    for (index, block) in document.blocks.iter().enumerate() {
        let Some((starts, rows)) = cut(index, block) else {
            continue;
        };
        let first = index + extra;
        extra += starts.len() - 1;
        cuts.push(Cut {
            block: index,
            first,
            starts,
            rows,
        });
    }
    Pieces {
        blocks: document.blocks.len(),
        cuts,
        made_for: None,
    }
}

/// The starts of the pieces of `block` if it is a line that is cut.
fn cut_line(text: &str, block: &Block, options: &LayoutOptions) -> Option<Vec<Pos>> {
    let Range { start, end } = block.source.start.offset..block.source.end.offset;
    if !is_source_line(block, options) || end - start <= PIECE_BYTES {
        return None;
    }
    let mut last = block.source.start;
    let starts = cut_starts(&text[start..end]).into_iter().map(|at| {
        let offset = start + at;
        last.col += text[last.offset..offset].chars().count();
        last.offset = offset;
        last
    });
    Some(starts.collect()).filter(|starts: &Vec<Pos>| starts.len() > 1)
}

/// Whether `block` is laid out as its source text with `options`, a
/// line that is cut when it is longer than [`PIECE_BYTES`].
pub(crate) fn is_source_line(block: &Block, options: &LayoutOptions) -> bool {
    options.format.is_none() && fallback::is_formatted(block)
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
        let start = cut.starts[k];
        let next = cut.starts.get(k + 1);
        Some(Piece {
            block,
            bytes: start.offset..next.map_or(source.end.offset, |next| next.offset),
            start,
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
        let first = self.of_block(block).start;
        let after = self.cut(block).map_or(0, |cut| cut.after(offset));
        first + after.saturating_sub(1)
    }

    /// The first row of piece `index`, if it is of a table that is cut.
    pub fn first_row(&self, index: usize) -> Option<FirstRow> {
        let c = self.cuts.partition_point(|cut| cut.first <= index);
        let cut = &self.cuts[c.checked_sub(1)?];
        let firsts = &cut.rows.as_ref()?.firsts;
        firsts.get(index - cut.first).copied()
    }

    /// The piece that has row `row` of the top-level block `block`, a table:
    /// where several start at one offset, the offset does not tell it.
    pub fn of_row(&self, block: usize, row: usize) -> usize {
        let rows = self.cut(block).and_then(|cut| cut.rows.as_ref());
        self.of_block(block).start + rows.map_or(0, |rows| rows.piece_of(row))
    }

    /// Whether they can be laid out at `width` with `options` and `glyphs`: a
    /// table that is cut is planned for one width, and what its cells are
    /// measured by. They are for one kind of
    /// [`format`](LayoutOptions::format), plan or none, whatever this says.
    pub fn are_for(&self, width: usize, options: &LayoutOptions, glyphs: Glyphs) -> bool {
        let made_for = self.made_for.as_ref();
        made_for.is_none_or(|made_for| made_for.is_for(width, options, glyphs))
    }

    /// The cut block `block`, if it is cut.
    fn cut(&self, block: usize) -> Option<&Cut> {
        let c = self.cuts.partition_point(|cut| cut.block < block);
        self.cuts.get(c).filter(|cut| cut.block == block)
    }

    /// Panics in a debug build if the tables are planned for something else
    /// than these.
    fn assert_made_for(&self, width: usize, options: &LayoutOptions, glyphs: Glyphs) {
        debug_assert!(
            self.are_for(width, options, glyphs),
            "pieces made for {:?} are laid out with {:?}",
            self.made_for,
            (width, options, glyphs)
        );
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

/// A builder holding the lines of `piece`, number `k` of the block that
/// `cut` cuts, as the full layout lays them out: the spacing above the
/// block for its first piece, then its rows of a table, or its source text
/// from the column of its start.
fn build_piece<'a>(
    document: &'a Document,
    cut: &Cut,
    k: usize,
    piece: &Piece,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Builder<'a> {
    let (text, block) = (document.text.text(), &document.blocks[piece.block]);
    let mut b = piece_builder(
        document,
        (piece.block, piece.bytes.clone()),
        width,
        options,
        glyphs,
    );
    if piece.first {
        let gap = spacing::blank_lines_above(&block.kind, piece.block);
        let previous = piece.block.checked_sub(1).map(|i| &document.blocks[i]);
        spacing::blank_lines(&mut b, &block.id, previous, block, gap);
    }
    if let Some(rows) = &cut.rows {
        let of_piece = rows.of_piece(block, k);
        rows.planned
            .lay_out(&mut b, text, block, of_piece, rows.ats[k]);
    } else {
        b.set_position(piece.start);
        fallback::source_piece(&mut b, text, block, piece.bytes.clone());
    }
    b
}

/// Lay out the pieces `range` (indices into `pieces`, cut at the last):
/// the lines of those pieces only, as the full layout has them. With
/// `previous`, a layout this function made of the pieces
/// `previous.1` from the same document text, width, options and glyph
/// set, the pieces of both ranges are moved out of it, by their block
/// and their row or their bytes, and only the others are laid out.
pub fn layout_pieces(
    document: &Document,
    pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
    previous: Option<(Layout, Range<usize>)>,
) -> Layout {
    pieces.assert_made_for(width, options, glyphs);
    let (mut previous, kept) = previous.unwrap_or_default();
    let reusable = lines_by_piece(document, pieces, &previous, kept.clone());
    let units_before = previous.map.into_lines();
    let mut lines_before = previous.lines.into_iter().zip(units_before).enumerate();
    let mut layout = Layout::default();
    let mut units = Vec::new();
    for (index, piece) in pieces_of(document, pieces, range) {
        let cut = pieces.cut(piece.block);
        if let Some(rows) = cut.and_then(|cut| cut.rows.as_ref()) {
            // Once for the pieces of it, laid out or not.
            let entry = rows.planned.entry();
            if layout.tables.last() != Some(entry) {
                layout.tables.push(entry.clone());
            }
        }
        if kept.contains(&index) {
            // Both layouts have the pieces in order, so what is passed over
            // here belongs to no later piece.
            let own = reusable.get(&index).cloned().unwrap_or_default();
            let from_own = lines_before.by_ref().skip_while(|(i, _)| *i < own.start);
            for (_, (line, line_units)) in from_own.take(own.len()) {
                layout.lines.push(line);
                units.push(line_units);
            }
            if cut.is_none() {
                let block = &document.blocks[piece.block].id;
                let own = |id: &str| top_level(id) == block;
                let tables = previous.tables.extract_if(.., |t| own(&t.block));
                layout.tables.extend(tables);
                let code_blocks = previous.code_blocks.extract_if(.., |c| own(&c.block));
                layout.code_blocks.extend(code_blocks);
            }
            continue;
        }
        let mut b = match cut {
            None => build_block(document, piece.block, width, options, glyphs),
            Some(cut) => {
                let k = index - cut.first;
                build_piece(document, cut, k, &piece, width, options, glyphs)
            }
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
/// it that has them. The lines of a piece follow one another, since a
/// layout is made a piece at a time, so a range has them all.
fn lines_by_piece(
    document: &Document,
    pieces: &Pieces,
    previous: &Layout,
    kept: Range<usize>,
) -> HashMap<usize, Range<usize>> {
    let blocks: HashMap<&str, usize> = pieces_of(document, pieces, kept)
        .map(|(_, piece)| (document.blocks[piece.block].id.as_str(), piece.block))
        .collect();
    let mut out: HashMap<usize, Range<usize>> = HashMap::new();
    for (i, line) in previous.lines.iter().enumerate() {
        if let Some(&block) = blocks.get(top_level(&line.block)) {
            let k = pieces.cut(block).map_or(0, |cut| cut.of_line(line));
            let piece = pieces.of_block(block).start + k;
            let own = out.entry(piece).or_insert(i..i);
            debug_assert_eq!(own.end, i, "a line apart from the others of piece {piece}");
            own.end = i + 1;
        }
    }
    out
}

/// Measure the pieces `range` (indices into `pieces`, cut at the last),
/// one [`BlockHeight`] per piece, as [`heights`](crate::heights)
/// measures blocks. A piece of a
/// cut line or table that does not start it has no `first_text`: a step to the
/// next block does not stop inside it.
pub fn heights_pieces(
    document: &Document,
    pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    range: Range<usize>,
) -> Vec<BlockHeight> {
    pieces.assert_made_for(width, options, glyphs);
    pieces_of(document, pieces, range)
        .map(|(index, piece)| {
            let Some(cut) = pieces.cut(piece.block) else {
                return measure(document, piece.block, width, options, glyphs);
            };
            let k = index - cut.first;
            if let Some(rows) = &cut.rows {
                let b = piece_builder(
                    document,
                    (piece.block, piece.bytes.clone()),
                    width,
                    options,
                    glyphs,
                );
                let own = rows.of_piece(&document.blocks[piece.block], k);
                return measure_rows(document, piece.block, &b, &rows.planned, own);
            }
            let text = &document.text.text()[piece.bytes.clone()];
            let mut measured = match plain_cells(text) {
                Some(cells) => plain_measure(std::iter::once(cells), width, options),
                None if !options.wrap_lines => chopped_measure(text, options),
                None => wrapped_measure(text, width, options).unwrap_or_else(|| {
                    let b = build_piece(document, cut, k, &piece, width, options, glyphs);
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
            let own = lines.get(&index).map(|own| &layout.lines[own.clone()]);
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
        let table = pieces_with_tables(&d, width, options, Glyphs::Unicode);
        let all = 0..table.len();
        let glyphs = Glyphs::Unicode;
        let layout = layout_pieces(&d, &table, width, options, glyphs, all.clone(), None);
        (
            heights_pieces(&d, &table, width, options, glyphs, all.clone()),
            measure_laid_out(&d, &table, options, &layout, all),
        )
    }

    /// A header, `above` rows with text, `empty` without and `below` with, of
    /// four cells: 128 rows to a piece.
    fn table(header: &str, above: usize, empty: usize, below: usize) -> Document {
        let row = "| a | b | c | d |\n";
        let text = [
            format!("words\n\n| {header} | | | |\n|---|---|---|---|\n"),
            row.repeat(above),
            "| | | | |\n".repeat(empty),
            row.repeat(below),
        ];
        pathlamp_markdown::parse("t.md", TextStore::from_bytes(text.concat().as_bytes()))
    }

    fn with_tables(d: &Document, width: usize) -> Pieces {
        pieces_with_tables(d, width, &LayoutOptions::default(), Glyphs::Unicode)
    }

    #[test]
    fn a_piece_of_a_table_says_its_first_row_and_the_last_with_text_up_to_it() {
        let d = table("h", 200, 500, 100);
        let pieces = with_tables(&d, 80);
        let first = |index| pieces.first_row(index).map(|first| (first.row, first.text));
        assert_eq!(first(0), None, "the paragraph");
        let of_table: Vec<_> = pieces.of_block(1).map(first).collect();
        let last = Some(200);
        assert_eq!(
            of_table,
            [
                Some((0, Some(0))),
                Some((128, Some(128))),
                Some((256, last)),
                Some((384, last)),
                Some((512, last)),
                Some((640, last)),
                Some((768, Some(768))),
            ]
        );
        assert_eq!(first(pieces.len()), None);
    }

    #[test]
    fn a_table_without_text_up_to_a_piece_has_no_row_with_any() {
        let d = table("", 0, 200, 1);
        let pieces = with_tables(&d, 80);
        let first: Vec<_> = pieces
            .of_block(1)
            .map(|index| pieces.first_row(index))
            .collect();
        let none = |row| Some(FirstRow { row, text: None });
        assert_eq!(first, [none(0), none(128)]);
    }

    #[test]
    fn the_piece_of_a_row_is_told_where_several_start_at_one_offset() {
        let d = table("h", 200, 500, 100);
        let pieces = with_tables(&d, 80);
        let first = pieces.of_block(1).start;
        for (row, piece) in [(0, 0), (127, 0), (128, 1), (383, 2), (384, 3), (800, 6)] {
            assert_eq!(pieces.of_row(1, row), first + piece, "row {row}");
        }
        let short = with_tables(&table("h", 5, 0, 0), 80);
        assert_eq!(short.of_row(1, 4), 1, "of a table that is not cut");
    }

    #[test]
    fn pieces_with_a_table_that_is_cut_are_for_what_it_is_planned_for() {
        let are_for = |d: &Document, width, options: &LayoutOptions| {
            with_tables(d, 80).are_for(width, options, Glyphs::Unicode)
        };
        let options = LayoutOptions::default();
        let unwrapped = LayoutOptions {
            wrap_lines: !options.wrap_lines,
            ..options.clone()
        };
        let tabs = LayoutOptions {
            tab_width: options.tab_width + 1,
            ..options.clone()
        };
        let long = table("h", 300, 0, 0);
        assert!(are_for(&long, 80, &options));
        assert!(are_for(&long, 80, &unwrapped));
        assert!(!are_for(&long, 81, &options));
        assert!(!are_for(&long, 80, &tabs));
        // Where none is cut there is no plan: they are for any.
        let short = table("h", 3, 0, 0);
        assert!(are_for(&short, 81, &tabs));
        let (pieces, all) = (with_tables(&short, 80), 0..2);
        layout_pieces(&short, &pieces, 40, &tabs, Glyphs::Ascii, all, None);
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
