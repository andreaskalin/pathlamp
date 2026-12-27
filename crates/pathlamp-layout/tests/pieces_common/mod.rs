//! Shared helpers of the piece tests (release 2, long-line-pieces):
//! documents with lines longer than [`PIECE_BYTES`], the cuts the story
//! gives such a line, an oracle for the rows of one piece, and the map
//! and sanitising checks of the layout properties, on such documents.

#![allow(dead_code)]

use pathlamp_layout::{
    Cell, Glyphs, Layout, LayoutOptions, Line, LineUnit, PIECE_BYTES, Piece, Pieces, line_width,
    pieces_with_tables,
};
use pathlamp_model::{Document, Span, SpanKind};
use pathlamp_text::{AmbiguousWidth, TextStore, graphemes, sanitise};
use proptest::prelude::*;

// ---------------------------------------------------------------------
// Documents.
// ---------------------------------------------------------------------

/// A text document of `text`: one `line` block per line, no spans.
pub fn text_doc(text: &str) -> Document {
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// The document as a source document's `line` blocks are: each
/// non-empty line with one `token` span over it, as `pathlamp-source`
/// gives them before highlighting.
pub fn token_doc(text: &str) -> Document {
    let plain = text_doc(text);
    let mut tokens = plain.clone();
    for (i, block) in tokens.blocks.iter_mut().enumerate() {
        let line = plain.text.line_text(i + 1).unwrap();
        if !line.is_empty() {
            block
                .spans
                .push(Span::new(SpanKind::Token, block.source, line));
        }
    }
    tokens
}

/// The document of `text` as a text document (`tokens` false) or as a
/// source document (`tokens` true).
pub fn doc(text: &str, tokens: bool) -> Document {
    if tokens {
        token_doc(text)
    } else {
        text_doc(text)
    }
}

/// A one-line document of `text` whose line is one `text` span over all
/// of it, as coloured input without escapes has it (P58): a line that
/// is never cut, laid out as a `text` line of that text is.
pub fn span_line_doc(text: &str) -> Document {
    let mut d = text_doc(text);
    let source = d.blocks[0].source;
    d.blocks[0]
        .spans
        .push(Span::new(SpanKind::Text, source, text));
    d
}

/// The options of the properties.
pub fn options(wrap: bool, tab_width: usize, wide: bool) -> LayoutOptions {
    let mut options = LayoutOptions {
        wrap_lines: wrap,
        tab_width,
        ..LayoutOptions::default()
    };
    if wide {
        options.width.ambiguous = AmbiguousWidth::Wide;
    }
    options
}

// ---------------------------------------------------------------------
// Lines and pieces.
// ---------------------------------------------------------------------

/// The text of a line: its runs concatenated.
pub fn text(line: &Line) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

/// Every line's text.
pub fn texts(l: &Layout) -> Vec<String> {
    l.lines.iter().map(text).collect()
}

/// The units of line `i` of `l`.
pub fn units(l: &Layout, i: usize) -> Vec<LineUnit> {
    l.map.units(i).collect()
}

/// The pieces of `d`, a document in which no table is cut: they are for any
/// width and set of glyphs, which a layout checks.
pub fn pieces(d: &Document, options: &LayoutOptions) -> Pieces {
    pieces_with_tables(d, 80, options, Glyphs::Unicode)
}

/// Every piece of the table, in order.
pub fn all_pieces(d: &Document, p: &Pieces) -> Vec<Piece> {
    (0..p.len())
        .map(|i| p.piece(d, i).expect("a piece below len"))
        .collect()
}

/// The start of every grapheme of `s`, and its end: its grapheme
/// boundaries.
pub fn boundaries(s: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 0;
    for g in graphemes(s) {
        out.push(at);
        at += g.len();
    }
    out.push(s.len());
    out
}

/// Where the story cuts a line of text `line`, as offsets into it: the
/// start of every piece. Piece `k` starts at the first grapheme
/// boundary at or after `k * PIECE_BYTES`; a piece is never empty, so a
/// grapheme that spans several such marks starts one piece only, and
/// none starts at the end of the line. A line of up to `PIECE_BYTES`
/// is one piece.
pub fn expected_starts(line: &str) -> Vec<usize> {
    let all = boundaries(line);
    let mut starts = vec![0];
    let mut k = 1;
    while k * PIECE_BYTES < line.len() {
        let at = all[all.partition_point(|&b| b < k * PIECE_BYTES)];
        if at < line.len() && at > *starts.last().unwrap() {
            starts.push(at);
        }
        k += 1;
    }
    starts
}

/// Whether the `line` block `index` of `d` is cut by the story's rule
/// for documents of `text_doc` and `token_doc`: longer than
/// `PIECE_BYTES`.
pub fn long(d: &Document, index: usize) -> bool {
    let s = d.blocks[index].source;
    s.end.offset - s.start.offset > PIECE_BYTES
}

// ---------------------------------------------------------------------
// Generators.
// ---------------------------------------------------------------------

pub fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Everything that is a unit of its own in a line: tabs, wide,
/// multibyte, combining (also a lone mark that joins the character
/// before it), zero-width, emoji sequences (ZWJ, skin tones), flags and
/// runs of regional indicators (odd and even), Hangul jamo and
/// syllables, Indic conjuncts (a consonant, a virama, a consonant; also
/// a lone virama), controls, escapes, bidi.
pub fn nasty() -> BoxedStrategy<String> {
    prop_oneof![
        lit("\t"),
        lit("  \t "),
        lit("é"),
        lit("e\u{301}"),
        lit("\u{301}"),
        lit("a\u{301}\u{302}\u{303}"),
        lit("\u{200b}"),
        lit("日本"),
        lit("😀"),
        lit("👨\u{200d}👩\u{200d}👧"),
        lit("🇸🇪"),
        lit("🇸🇪🇳🇴🇩🇰"),
        lit("🇸🇪🇳"),
        lit("\u{1f1f8}"),
        lit("👍🏽"),
        lit("👩🏽\u{200d}💻"),
        lit("\u{200d}"),
        lit("\u{1100}\u{1161}\u{11a8}"),
        lit("\u{1100}\u{1100}"),
        lit("\u{1161}"),
        lit("한국어"),
        lit("क्ष"),
        lit("स्\u{200d}त्र"),
        lit("\u{94d}"),
        lit("\x1b[31m"),
        lit("\x1b"),
        lit("\x7f"),
        lit("\0"),
        lit("\u{85}"),
        lit("\u{202e}"),
        lit("\u{feff}"),
    ]
    .boxed()
}

/// A stretch of a line: printable ASCII, or a unit of its own.
pub fn fragment() -> BoxedStrategy<String> {
    prop_oneof![
        6 => "[ -~]{1,120}".boxed(),
        4 => nasty(),
    ]
    .boxed()
}

/// A line of up to a few hundred bytes, possibly empty.
pub fn short_line() -> BoxedStrategy<String> {
    prop::collection::vec(fragment(), 0..6)
        .prop_map(|v| v.concat())
        .boxed()
}

/// Printable ASCII filler of exactly `len` bytes.
fn filler(len: usize) -> String {
    "the quick brown fox jumps over the lazy dog 0123456789 "
        .chars()
        .cycle()
        .take(len)
        .collect()
}

/// `line` ended by printable ASCII and made at least `min` bytes long
/// with it: a line longer than `n * PIECE_BYTES` then has a grapheme
/// boundary at or after that mark and before its end, so `n + 1`
/// pieces.
fn finish(mut line: String, min: usize) -> String {
    line.push_str(&filler(16));
    if line.len() < min {
        line.push_str(&filler(min - line.len()));
    }
    line
}

/// A line of at least `min` bytes (and about two pieces more at most):
/// a short pattern repeated, so that the cuts fall anywhere in it; or
/// filler with a unit of its own across or just before every cut; or a
/// grapheme longer than a piece (a letter with thousands of combining
/// marks), which a cut never splits; or a sequence of over a kilobyte
/// whose grapheme rules need context from its start (regional
/// indicators, an emoji ZWJ sequence, an Indic conjunct) across the
/// first cut.
pub fn long_line(min: usize) -> BoxedStrategy<String> {
    let repeated = (
        prop::collection::vec(fragment(), 1..10),
        min..=min + 2 * PIECE_BYTES,
    )
        .prop_map(move |(pattern, len)| {
            // A letter first, so that no grapheme is longer than the
            // pattern (a pattern of lone marks would be one grapheme).
            let pattern = format!("x{}", pattern.concat());
            let mut out = String::with_capacity(len + pattern.len());
            while out.len() < len {
                out.push_str(&pattern);
            }
            finish(out, min)
        });
    let straddled = (
        prop::collection::vec((0usize..8, nasty()), 1..=3),
        prop::collection::vec(fragment(), 0..4),
    )
        .prop_map(move |(cuts, tail)| {
            let mut out = String::new();
            for (k, (before, unit)) in cuts.into_iter().enumerate() {
                let mark = (k + 1) * PIECE_BYTES;
                let to = mark.saturating_sub(before).max(out.len());
                out.push_str(&filler(to - out.len()));
                out.push_str(&unit);
            }
            out.push_str(&tail.concat());
            finish(out, min)
        });
    let cluster =
        (0usize..64, PIECE_BYTES / 2..PIECE_BYTES + 64).prop_map(move |(before, marks)| {
            let mut out = filler(PIECE_BYTES - before);
            out.push('e');
            out.push_str(&"\u{301}".repeat(marks));
            out.push_str("tail\tend");
            // A piece more after the grapheme, so that the line still has
            // three pieces or more.
            let at_least = min.max(out.len() + PIECE_BYTES + 1);
            finish(out, at_least)
        });
    // A sequence whose grapheme rules need context from far before a
    // mark: a run of regional indicators (pairs count from the run's
    // start), an emoji ZWJ sequence or an Indic conjunct with a long run
    // of marks before its joiner, longer than a kilobyte. The mark falls
    // anywhere in it, or at its last seam (before the last character),
    // which needs the most context.
    let context = (
        0usize..3,
        260usize..700,
        any::<bool>(),
        any::<prop::sample::Index>(),
    )
        .prop_map(move |(kind, n, seam, at)| {
            let unit = match kind {
                0 => "\u{1f1f8}".repeat(n),
                1 => format!("👨{}\u{200d}👩", "\u{301}".repeat(n)),
                _ => format!("क{}\u{94d}ष", "\u{93c}".repeat(n)),
            };
            let last = unit.char_indices().last().expect("a unit").0;
            let before = if seam { last } else { at.index(unit.len()) };
            let mut out = filler(PIECE_BYTES - before);
            out.push_str(&unit);
            out.push_str("tail\tend");
            finish(out, min)
        });
    prop_oneof![
        5 => repeated.boxed(),
        4 => straddled.boxed(),
        1 => cluster.boxed(),
        2 => context.boxed(),
    ]
    .boxed()
}

/// A line ending.
pub fn ending() -> BoxedStrategy<String> {
    prop_oneof![lit("\n"), lit("\r\n"), lit("\r")].boxed()
}

/// The text of a document with one or two lines longer than
/// `PIECE_BYTES` (one of them at least `min` bytes long) and short
/// lines before, between and after them, each line ended by `\n`,
/// `\r\n` or a lone `\r` (the last one maybe not ended).
pub fn long_text(min: usize) -> BoxedStrategy<String> {
    (
        long_line(min),
        prop::collection::vec(long_line(PIECE_BYTES + 1), 0..=1),
        prop::collection::vec(short_line(), 0..4),
        prop::collection::vec(ending(), 8),
        any::<prop::sample::Index>(),
        any::<bool>(),
    )
        .prop_map(|(first, more, shorts, endings, at, ended)| {
            let mut lines = shorts;
            let mut longs = vec![first];
            longs.extend(more);
            for (k, line) in longs.into_iter().enumerate() {
                let i = (at.index(lines.len() + 1) + k).min(lines.len());
                lines.insert(i, line);
            }
            let mut out = String::new();
            for (i, line) in lines.iter().enumerate() {
                out.push_str(line);
                if i + 1 < lines.len() || ended {
                    out.push_str(&endings[i % endings.len()]);
                }
            }
            out
        })
        .boxed()
}

/// A layout width: narrow (many rows, one grapheme each) or ordinary.
pub fn any_width() -> BoxedStrategy<usize> {
    prop_oneof![1usize..=4, 5usize..=120].boxed()
}

/// The case count: `cases` unless `PROPTEST_CASES` says otherwise. Each
/// case lays out tens of kilobytes several times.
pub fn config(cases: u32) -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = cases;
    }
    config
}

// ---------------------------------------------------------------------
// Oracles and checks.
// ---------------------------------------------------------------------

/// The rows piece `piece` of a cut line should have: those of a line of
/// its text alone (laid out as a line of `text` spans, which is never
/// cut), at the same width and options, with every offset moved to the
/// piece's place: each row's text, the offsets its source starts and
/// ends at, and its units.
pub fn alone(
    d: &Document,
    piece: &Piece,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Vec<(String, usize, usize, Vec<LineUnit>)> {
    let shift = piece.bytes.start;
    let own = span_line_doc(&d.text.text()[piece.bytes.clone()]);
    let l = pathlamp_layout::layout(&own, width, options, glyphs);
    rows(&l, 0..l.lines.len(), shift)
}

/// Rows `range` of `l` as [`alone`] gives them, offsets moved by
/// `shift`.
pub fn rows(
    l: &Layout,
    range: std::ops::Range<usize>,
    shift: usize,
) -> Vec<(String, usize, usize, Vec<LineUnit>)> {
    range
        .map(|i| {
            let line = &l.lines[i];
            let units = units(l, i)
                .into_iter()
                .map(|u| LineUnit {
                    offset: u.offset + shift,
                    ..u
                })
                .collect();
            (
                text(line),
                line.source.start.offset + shift,
                line.source.end.offset + shift,
                units,
            )
        })
        .collect()
}

/// No run holds a control, escape or bidi character: every run's text
/// is what sanitising leaves it.
pub fn runs_are_sanitised(l: &Layout) -> Result<(), TestCaseError> {
    for r in l.lines.iter().flat_map(|l| &l.runs) {
        prop_assert!(!r.text.chars().any(char::is_control), "{:?}", r.text);
        prop_assert_eq!(sanitise(&r.text), r.text.as_str());
    }
    Ok(())
}

/// Every row's `source` positions are those the store gives its
/// offsets: the line and the column counted from the start of the line.
pub fn positions_are_the_stores(d: &Document, l: &Layout) -> Result<(), TestCaseError> {
    for (i, line) in l.lines.iter().enumerate() {
        for pos in [line.source.start, line.source.end] {
            prop_assert_eq!(
                Ok(pos),
                d.text.offset_to_pos(pos.offset),
                "row {} {:?}",
                i,
                text(line)
            );
        }
    }
    Ok(())
}

/// The map's round trip on every row of `l` (`props.rs`'s
/// `cells_round_trip`, strict, and `source_wrap.rs`'s check): every
/// cell of a row maps to a source offset inside its row's source; the
/// offset maps back to the first cell of its unit, on the same row, at
/// or left of it, every cell between showing the same offset; and the
/// start of every unit at least one cell wide maps to that unit's cell.
/// The one exception is the cells at the start of a row before its
/// first unit: the rest of a tab wider than a row, split over rows,
/// maps to nothing (`wrap.rs`, `hard_wrap_items`).
pub fn cells_round_trip(d: &Document, l: &Layout) -> Result<(), TestCaseError> {
    for (i, line) in l.lines.iter().enumerate() {
        let block = d
            .blocks
            .iter()
            .find(|b| b.id == line.block)
            .expect("a row's block is a top-level block");
        let shown = units(l, i);
        let end = shown.iter().map(|u| u.col + u.width).max().unwrap_or(0);
        let start = shown.first().map_or(0, |u| u.col);
        for col in 0..end {
            let at = Cell { line: i, col };
            let o = l.map.to_source(at);
            if col < start && o.is_none() {
                continue;
            }
            prop_assert!(
                o.is_some(),
                "cell {:?} of {:?} maps nowhere",
                at,
                text(line)
            );
            let o = o.unwrap();
            prop_assert!(
                block.source.start.offset <= o && o <= block.source.end.offset,
                "cell {:?} -> {} outside block {}",
                at,
                o,
                &block.id
            );
            prop_assert!(
                line.source.start.offset <= o && o <= line.source.end.offset,
                "cell {:?} -> {} outside its row's source {:?}",
                at,
                o,
                line.source
            );
            let first = l.map.to_cell(o).expect("a shown offset maps back");
            prop_assert_eq!(l.map.to_source(first), Some(o), "cell {:?}", at);
            prop_assert_eq!(first.line, i, "cell {:?} back to {:?}", at, first);
            prop_assert!(first.col <= col, "cell {:?} back to {:?}", at, first);
            for c in first.col..=col {
                prop_assert_eq!(l.map.to_source(Cell { line: i, col: c }), Some(o));
            }
        }
        for u in units(l, i).into_iter().filter(|u| u.width > 0) {
            prop_assert_eq!(
                l.map.to_cell(u.offset),
                Some(Cell {
                    line: i,
                    col: u.col
                }),
                "offset {} on row {}",
                u.offset,
                i
            );
        }
    }
    Ok(())
}

/// Every source offset of `bytes` maps to a cell on a row of `l`, at
/// most at that row's end.
pub fn every_offset_maps_to_a_cell(
    d: &Document,
    l: &Layout,
    bytes: std::ops::Range<usize>,
) -> Result<(), TestCaseError> {
    let t = d.text.text();
    // A row's end: that of its units, or of its text when it ends in
    // cells that map to nothing (the rest of a tab split over rows).
    let narrow = LayoutOptions::default();
    let ends: Vec<usize> = (0..l.lines.len())
        .map(|i| {
            let units = l.map.units(i).map(|u| u.col + u.width).max();
            units.unwrap_or(0).max(line_width(&l.lines[i], &narrow))
        })
        .collect();
    for o in bytes.filter(|&o| t.is_char_boundary(o)) {
        let c = l.map.to_cell(o);
        prop_assert!(c.is_some(), "offset {} maps nowhere", o);
        let c = c.unwrap();
        prop_assert!(c.line < l.lines.len());
        prop_assert!(c.col <= ends[c.line], "offset {} at {:?}", o, c);
    }
    Ok(())
}

/// The rows of `l` show every grapheme of `bytes` (a stretch of one
/// line made of whole pieces), each on exactly one row and in order:
/// the start offsets of the rows' units are the grapheme starts of the
/// stretch, as the pieces have them.
pub fn shows_every_grapheme_once(
    d: &Document,
    l: &Layout,
    pieces: &[Piece],
) -> Result<(), TestCaseError> {
    let t = d.text.text();
    let mut want = Vec::new();
    for piece in pieces {
        let b = boundaries(&t[piece.bytes.clone()]);
        want.extend(b[..b.len() - 1].iter().map(|o| o + piece.bytes.start));
    }
    let shown: Vec<usize> = (0..l.lines.len())
        .flat_map(|i| units(l, i).into_iter().map(|u| u.offset))
        .collect();
    prop_assert_eq!(shown, want);
    Ok(())
}
