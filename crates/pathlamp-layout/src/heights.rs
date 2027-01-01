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
//! alone (see [`Pieces`](crate::Pieces)), for a viewer that measures a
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
//! the builder's own rule for a grapheme. When the layout wraps lines,
//! such a piece's rows are counted without laying it out too: its
//! graphemes are collected as the builder collects them and placed in
//! rows by the hard wrap's rules, keeping none, a run of printable ASCII
//! a row at a time (`wrapped_measure`). An entry of a list, a `line`
//! block that is one link, is measured as such a piece when the layout
//! does not wrap lines. With a plan of formatted data
//! in the options ([`LayoutOptions::format`]) such a line is laid out as the plan's
//! rows, so its height is counted from them instead: each row's cells
//! (indent, pieces, the space after a key's colon) over the room its
//! indent leaves (see the `format` module). A table is measured by its
//! columns, from the text of its cells, and lines are counted only in
//! cells wider than their column (see the `table` module); one in a list or
//! a quote is a part of that block. Of a drawing of a diagram, at any depth,
//! only the widest row is laid out, and the others are counted. Every other
//! block is laid out by the block builder, as the layout does, and only its lines'
//! counts and widths are kept: the runs, the units and the position map
//! are dropped with the builder.

use std::borrow::Cow;
use std::ops::Range;

use crate::builder::{Builder, collect, shown};
use crate::table::Planned;
use crate::wrap::HardRows;
use crate::{
    BlockId, Glyphs, LayoutOptions, Line, PIECE_BYTES, block_builder, fallback, fill_block, format,
    line_width, pieces, spacing,
};
use pathlamp_model::{BlockKind, Document};
use pathlamp_text::{LineUnit, graphemes, is_printable_ascii, line_units, row_width, width_of};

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
    } else if !options.wrap_lines
        && let Some(entry) = fallback::entry_text(document.text.text(), block)
    {
        return match plain_cells(entry) {
            Some(cells) => plain_measure(std::iter::once(cells), width, options),
            None => chopped_measure(entry, options),
        };
    } else if matches!(block.kind, BlockKind::Table { .. }) {
        let b = block_builder(document, index, width, options, glyphs);
        if let Some(planned) = Planned::of(&b, document.text.text(), block) {
            return measure_rows(document, index, &b, &planned, 0..block.rows.len());
        }
    }
    let mut b = block_builder(document, index, width, options, glyphs);
    b.only_heights = true;
    fill_block(&mut b, document, index);
    let mut measured = summarise(&b.lines, options);
    add_left_out(&mut measured, &b.rows_left_out);
    measured
}

/// Has `measured` the rows of drawings that its builder left out
/// ([`Builder::rows_left_out`]): each has text, and comes after the top of its
/// frame, so the first line with text is where it was.
fn add_left_out(measured: &mut BlockHeight, left_out: &[(usize, usize)]) {
    let rows_to = |line: usize| -> usize {
        let before = left_out.iter().filter(|(after, _)| *after <= line);
        before.map(|(_, rows)| rows).sum()
    };
    for start in &mut measured.heading_starts {
        *start += rows_to(*start);
    }
    measured.height += rows_to(measured.height);
}

/// The measure of the rows `rows` of the top-level table at `index`,
/// `planned` with the options of `b`, the spacing above it with the first.
pub(crate) fn measure_rows(
    document: &Document,
    index: usize,
    b: &Builder<'_>,
    planned: &Planned,
    rows: Range<usize>,
) -> BlockHeight {
    let block = &document.blocks[index];
    let above = if rows.start == 0 {
        spacing::blank_lines_above(&block.kind, index)
    } else {
        0
    };
    let mut measured = planned.measure(b, document.text.text(), block, rows);
    measured.height += above;
    measured.first_text = measured.first_text.map(|line| above + line);
    measured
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

/// The measure of `text`, a piece of a cut line or an entry of a list,
/// laid out as one row (the layout does not wrap lines), counted
/// without laying it out: one line, with text unless the piece is empty
/// (every grapheme shows as something), as wide as the row the builder
/// shows. The width is counted from the bytes ([`row_width`]): printable
/// ASCII one cell a byte, the stretches between as their graphemes are
/// wide, and only a stretch with a tab or a character sanitising
/// replaces by the builder's rule for each grapheme ([`shown`]).
pub(crate) fn chopped_measure(text: &str, options: &LayoutOptions) -> BlockHeight {
    let mut last = String::new();
    // The row of the stretch, as the builder shows it, measured as one.
    let mut row = String::new();
    let widest = row_width(text, options.width, &mut |stretch, col, before| {
        last.clear();
        last.push_str(before);
        row.clear();
        graphemes(stretch).fold(0, |added, g| {
            let (shows, width) = shown(g, col + added, &mut last, options);
            row.push_str(&shows);
            added + width
        });
        width_of(&row, options.width)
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

/// The measure of `text`, a piece of a cut line, wrapped hard at
/// `width` (the layout wraps lines), counted without laying it out:
/// its units are collected as the builder collects them and placed in
/// rows by the hard wrap's rules ([`HardRows`]), keeping none. Its
/// graphemes come from [`line_units`], a run of printable ASCII placed
/// from its bytes. A grapheme that follows the one before it shown as
/// itself does not join it (both are graphemes of the text): when it is
/// shown as itself too, it adds as many cells as it has alone and starts
/// a cluster, as the builder finds; any other is collected by the
/// builder's rule ([`collect`]). `None` when `text` has a line ending,
/// which the builder breaks the line at.
pub(crate) fn wrapped_measure(
    text: &str,
    width: usize,
    options: &LayoutOptions,
) -> Option<BlockHeight> {
    if text.contains('\n') {
        return None;
    }
    let mut wrapped = Wrapped {
        rows: HardRows::new(width, options.width),
        options,
        col: 0,
        own: Some(""),
        last: String::new(),
    };
    line_units(text, options.width, &mut |unit| match unit {
        LineUnit::Plain(run) => wrapped.plain(run),
        LineUnit::Grapheme(g, itself) => wrapped.grapheme(g, itself),
    });
    Some(wrapped.rows.finish())
}

/// A line being measured by [`wrapped_measure`].
struct Wrapped<'t, 'o> {
    rows: HardRows,
    options: &'o LayoutOptions,
    /// The column of the logical line, as the builder counts it.
    col: usize,
    /// The grapheme before when it is shown as itself; else `last` is
    /// the line's last grapheme as the builder has it.
    own: Option<&'t str>,
    last: String,
}

impl<'t> Wrapped<'t, '_> {
    /// A run of printable ASCII, each byte a grapheme of the line: after
    /// a grapheme shown as itself or printable ASCII (a tab's last space),
    /// each byte is one cell that starts a cluster.
    fn plain(&mut self, run: &'t str) {
        let mut run = run;
        let plain_last = |last: &str| matches!(last.as_bytes(), [b' '..=b'~']);
        while self.own.is_none() && !plain_last(&self.last) && !run.is_empty() {
            self.grapheme(&run[..1], Some(1));
            run = &run[1..];
        }
        if !run.is_empty() {
            self.rows.push_plain(run);
            self.col += run.len();
            self.own = Some(&run[run.len() - 1..]);
        }
    }

    /// The grapheme `g`, as wide as `itself` when it is shown as itself.
    fn grapheme(&mut self, g: &'t str, itself: Option<usize>) {
        if let Some(before) = self.own {
            if let Some(width) = itself {
                self.rows.push(g, width, width, true);
                self.col += width;
                self.own = Some(g);
                return;
            }
            self.last.clear();
            self.last.push_str(before);
        }
        let unit = collect(g, self.col, &mut self.last, self.options);
        self.rows
            .push(&unit.text, unit.width, unit.alone, unit.new_cluster);
        self.col += unit.width;
        self.own = (g != "\t" && matches!(unit.text, Cow::Borrowed(_))).then_some(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_block;
    use pathlamp_model::Document;
    use pathlamp_text::{AmbiguousWidth, TextStore, WidthOptions};
    use proptest::prelude::*;

    /// The measure the layout gives `text`, one line of a text document
    /// of at most `PIECE_BYTES`, wrapped at `width`.
    fn laid_out(text: &str, width: usize, options: &LayoutOptions) -> BlockHeight {
        let d = Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()));
        assert_eq!(d.blocks.len(), 1, "{text:?} is one line");
        let b = build_block(&d, 0, width, options, Glyphs::Unicode);
        summarise(&b.lines, options)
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

    /// A line of printable ASCII and of what is not: wide characters,
    /// combining marks alone and after a letter, tabs, ambiguous
    /// characters, flags, joined emoji, a prepended mark, controls and
    /// bidi characters sanitising replaces, spaces of every kind.
    fn line() -> impl Strategy<Value = String> {
        let atom = prop_oneof![
            6 => "[ -~]{1,8}".boxed(),
            2 => Just(" ".to_string()).boxed(),
            3 => Just("\t".to_string()).boxed(),
            2 => Just("\u{6f22}".to_string()).boxed(),
            1 => Just("\u{ff21}".to_string()).boxed(),
            2 => Just("\u{1f600}".to_string()).boxed(),
            2 => Just("e\u{301}".to_string()).boxed(),
            3 => Just("\u{301}".to_string()).boxed(),
            1 => Just("\u{301}\u{301}".to_string()).boxed(),
            1 => Just("\u{e9}".to_string()).boxed(),
            2 => Just("\u{b1}".to_string()).boxed(),
            2 => Just("\u{3b1}".to_string()).boxed(),
            1 => Just("\u{2026}".to_string()).boxed(),
            1 => Just("\u{1f1f8}\u{1f1ea}".to_string()).boxed(),
            1 => Just("\u{1f1f8}".to_string()).boxed(),
            1 => Just("\u{1f468}\u{200d}\u{1f469}".to_string()).boxed(),
            1 => Just("\u{2764}\u{fe0f}".to_string()).boxed(),
            1 => Just("\u{600}".to_string()).boxed(),
            1 => Just("\u{200b}".to_string()).boxed(),
            1 => Just("\u{a0}".to_string()).boxed(),
            1 => Just("\x1b".to_string()).boxed(),
            1 => Just("\x7f".to_string()).boxed(),
            1 => Just("\u{202e}".to_string()).boxed(),
            1 => Just("\u{85}".to_string()).boxed(),
        ];
        prop::collection::vec(atom, 1..40).prop_map(|atoms| atoms.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        /// A line wrapped hard measures as the layout lays it out, at
        /// widths from one cell up, with any tab width and ambiguous
        /// characters narrow or wide.
        #[test]
        fn a_wrapped_line_measures_as_laid_out(
            text in line(),
            width in 1usize..=24,
            tab_width in 0usize..9,
            wide in any::<bool>(),
        ) {
            let options = wrapped(tab_width, wide);
            prop_assert_eq!(
                wrapped_measure(&text, width, &options),
                Some(laid_out(&text, width, &options))
            );
        }
    }

    #[test]
    fn a_combining_mark_at_a_row_start_measures_as_laid_out() {
        for text in [
            "ab\u{301}c",
            "a\u{6f22}\u{301}\u{301}x",
            "\u{301}\u{301}\u{301}a\t\u{301}b",
        ] {
            for width in 1..=4 {
                let options = wrapped(4, false);
                assert_eq!(
                    wrapped_measure(text, width, &options),
                    Some(laid_out(text, width, &options)),
                    "{text:?} at {width}"
                );
            }
        }
    }

    #[test]
    fn a_tab_wider_than_a_row_measures_as_laid_out() {
        for text in ["\t", "a\tb", "\u{301}\tb", "\u{6f22}\t\t"] {
            for (width, tab_width) in [(1, 8), (3, 8), (2, 3), (5, 8)] {
                let options = wrapped(tab_width, true);
                assert_eq!(
                    wrapped_measure(text, width, &options),
                    Some(laid_out(text, width, &options)),
                    "{text:?} at {width}, tabs of {tab_width}"
                );
            }
        }
    }
}
