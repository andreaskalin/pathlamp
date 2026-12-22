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

use std::borrow::Cow;
use std::ops::Range;

use crate::builder::{collect, shown};
use crate::wrap::HardRows;
use crate::{
    BlockId, Glyphs, LayoutOptions, Line, PIECE_BYTES, build_block, fallback, format, line_width,
    pieces,
};
use pathlamp_model::{BlockKind, Document};
use pathlamp_text::{grapheme_width, graphemes, is_printable_ascii, row_width, sanitise, width_of};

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
/// rows by the hard wrap's rules ([`HardRows`]), keeping none. A run of
/// printable ASCII is placed from its bytes, without segmenting it; the
/// stretches between are cut as [`row_width`] cuts them, at a pair of
/// printable ASCII bytes, and their graphemes found by [`each_grapheme`].
/// A grapheme that follows the one before it shown as itself does not
/// join it (it is a grapheme of the text): when it is shown as itself
/// too, it adds as many cells as it has alone and starts a cluster,
/// which is what the builder finds; any other grapheme is collected by
/// the builder's rule ([`collect`]). `None` when `text` has a line
/// ending, which the builder breaks the line at.
pub(crate) fn wrapped_measure(
    text: &str,
    width: usize,
    options: &LayoutOptions,
) -> Option<BlockHeight> {
    let bytes = text.as_bytes();
    let mut rows = HardRows::new(width, options.width);
    let (mut col, mut last) = (0, String::new());
    // The grapheme before when it is shown as itself, else `last` is the
    // line's last grapheme as the builder has it.
    let mut own = Some("");
    let mut at = 0;
    while at < bytes.len() {
        let run = bytes[at..]
            .iter()
            .position(|&byte| !printable(byte))
            .unwrap_or(bytes.len() - at);
        // The last printable byte before a stretch is segmented with it:
        // a combining mark may join it.
        let plain = if at + run == bytes.len() {
            bytes.len()
        } else {
            at + run.saturating_sub(1)
        };
        if plain > at {
            rows.push_plain(&text[at..plain]);
            col += plain - at;
            own = Some(&text[plain - 1..plain]);
        }
        if plain == bytes.len() {
            break;
        }
        let end = stretch_end(bytes, at + run);
        let stretch = &text[plain..end];
        if stretch.contains('\n') {
            return None;
        }
        each_grapheme(stretch, |g| {
            let shows_itself = !g.bytes().any(suspect) || matches!(sanitise(g), Cow::Borrowed(_));
            if let Some(before) = own {
                if g != "\t" && shows_itself {
                    let width = match g.as_bytes() {
                        [_] => 1,
                        _ => grapheme_width(g, options.width),
                    };
                    rows.push(g, width, width, true);
                    col += width;
                    own = Some(g);
                    return;
                }
                last.clear();
                last.push_str(before);
            }
            let unit = collect(g, col, &mut last, options);
            rows.push(&unit.text, unit.width, unit.alone, unit.new_cluster);
            col += unit.width;
            own = (g != "\t" && matches!(unit.text, Cow::Borrowed(_))).then_some(g);
        });
        at = end;
    }
    Some(rows.finish())
}

/// Calls `f` with each grapheme of `stretch`, in order, as [`graphemes`]
/// gives them. There is a boundary between two characters when either
/// is a tab (a control) or both are [`other`]; a character with one on
/// each side is a grapheme alone, without segmenting it, and the text
/// between two boundaries is segmented alone, as it may be: no rule of
/// segmentation looks back past a character that is `other`.
fn each_grapheme<'t>(stretch: &'t str, mut f: impl FnMut(&'t str)) {
    let mut whole = |part: &'t str| {
        if part.chars().nth(1).is_none() {
            f(part);
        } else {
            graphemes(part).for_each(&mut f);
        }
    };
    let mut start = 0;
    let mut chars = stretch.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        let Some(&(next, n)) = chars.peek() else {
            break;
        };
        if c == '\t' || n == '\t' || (other(c) && other(n)) {
            whole(&stretch[start..next]);
            start = next;
        }
    }
    if start < stretch.len() {
        whole(&stretch[start..]);
    }
}

/// Whether `c` is one of a set of characters whose grapheme cluster
/// break property is Other: no rule joins one to an `other` character
/// before or after it. Printable ASCII, and the letters, punctuation,
/// symbols, kana, ideographs and emoji of the blocks below, without
/// their marks and format characters.
fn other(c: char) -> bool {
    matches!(
        u32::from(c),
        0x20..=0x7e
            | 0xa0..=0xac
            | 0xae..=0x2ff
            | 0x370..=0x482
            | 0x48a..=0x52f
            | 0x1e00..=0x1fff
            | 0x2000..=0x200a
            | 0x2010..=0x2027
            | 0x202f..=0x205f
            | 0x2070..=0x20cf
            | 0x20f1..=0x2bff
            | 0x3000..=0x3029
            | 0x3030..=0x303f
            | 0x3041..=0x3096
            | 0x309b..=0x30ff
            | 0x3400..=0x4dbf
            | 0x4e00..=0x9fff
            | 0xff01..=0xff9d
            | 0xffa0..=0xffef
            | 0x1f300..=0x1f3fa
            | 0x1f400..=0x1f64f
            | 0x1f680..=0x1f6ff
            | 0x1f900..=0x1f9ff
            | 0x20000..=0x2fa1f
    )
}

/// Whether `byte` is printable ASCII: a space or a visible character.
fn printable(byte: u8) -> bool {
    matches!(byte, b' '..=b'~')
}

/// Whether `byte` may be part of a character [`sanitise`] replaces: a
/// byte below a space or DEL, or the lead byte of C1 controls (0xC2),
/// of the bidi embeddings and isolates (0xE2) or of tag characters
/// (0xF3), as [`row_width`] tells.
fn suspect(byte: u8) -> bool {
    matches!(byte, 0x00..=0x1f | 0x7f | 0xc2 | 0xe2 | 0xf3)
}

/// The end of the stretch that holds the byte at `from`, as
/// [`row_width`] ends it: just after the first byte at or after it that
/// a printable ASCII byte follows, when it is printable ASCII too; the
/// end of `bytes` when there is none.
fn stretch_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .windows(2)
        .position(|pair| printable(pair[0]) && printable(pair[1]))
        .map_or(bytes.len(), |pair| from + pair + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// Every character `other` holds has the grapheme cluster break
    /// property Other: it is no extend, spacing mark or joiner (it does
    /// not join a letter before it), no prepended mark (no letter after
    /// it), no control (a combining mark joins it), no regional
    /// indicator nor Hangul jamo or syllable (it does not join itself, a
    /// vowel or a final jamo).
    #[test]
    fn every_other_character_breaks_as_other() {
        let count = |s: String| graphemes(&s).count();
        for c in (0..=0x2fa1f)
            .filter_map(char::from_u32)
            .filter(|&c| other(c))
        {
            assert!(
                count(format!("x{c}")) == 2
                    && count(format!("{c}x")) == 2
                    && count(format!("{c}{c}")) == 2
                    && count(format!("{c}\u{1161}")) == 2
                    && count(format!("{c}\u{11a8}")) == 2
                    && count(format!("{c}\u{301}")) == 1,
                "U+{:04X}",
                u32::from(c)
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
