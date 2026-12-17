//! The properties of release 2's long-line-pieces, on documents with
//! lines longer than [`PIECE_BYTES`] (ASCII, wide and combining
//! characters, tabs, control characters; `\n`, `\r\n` and lone `\r`
//! endings; short lines between them), wrapped and not:
//!
//! * criterion 1: the piece table covers every block exactly, cuts a
//!   line where the story says, at grapheme boundaries only;
//! * criterion 2: `layout` is the layouts of `layout_pieces` over any
//!   split of the pieces, put together, with and without a previous
//!   window to reuse; each piece of a cut line is laid out as a line of
//!   its text alone; `heights_pieces` measures each piece;
//! * criterion 3: the map's properties and the stores positions, for
//!   the whole layout and a window that starts and ends inside a line;
//! * criterion 4: run text is sanitised in every piece.
//!
//! Every property first checks that its document is cut (it has more
//! pieces than blocks): the generators always give a line longer than
//! `PIECE_BYTES`.

mod pieces_common;

use pathlamp_layout::{
    Glyphs, Layout, LayoutOptions, LineUnit, PIECE_BYTES, Piece, Pieces, heights_pieces, layout,
    layout_pieces, line_width, measure_laid_out, pieces,
};
use pathlamp_model::Document;
use pieces_common::{
    all_pieces, alone, any_width, boundaries, cells_round_trip, config, doc, ending,
    every_offset_maps_to_a_cell, expected_starts, long_text, options, positions_are_the_stores,
    rows, runs_are_sanitised, short_line, shows_every_grapheme_once,
};
use proptest::prelude::*;

type Rows = Vec<(String, usize, usize, Vec<LineUnit>)>;

/// The rows of `l` with their sources and units, and their classes and
/// blocks: what "the same lines and position map" compares.
fn everything(l: &Layout) -> (Vec<pathlamp_layout::Line>, Rows) {
    (l.lines.clone(), rows(l, 0..l.lines.len(), 0))
}

/// The document is cut: it has more pieces than blocks.
fn is_cut(d: &Document, p: &Pieces) -> Result<(), TestCaseError> {
    prop_assert!(
        p.len() > d.blocks.len(),
        "{} pieces for {} blocks, with a line of {} bytes",
        p.len(),
        d.blocks.len(),
        d.blocks
            .iter()
            .map(|b| b.source.end.offset - b.source.start.offset)
            .max()
            .unwrap_or(0)
    );
    Ok(())
}

/// Range boundaries over `0..len` from `cuts`: the ranges of a split.
fn split(len: usize, cuts: &[prop::sample::Index]) -> Vec<std::ops::Range<usize>> {
    let mut at: Vec<usize> = cuts.iter().map(|c| c.index(len + 1)).collect();
    at.push(0);
    at.push(len);
    at.sort_unstable();
    at.dedup();
    at.windows(2).map(|w| w[0]..w[1]).collect()
}

/// A range of `0..len` from two indices.
fn range(len: usize, a: prop::sample::Index, b: prop::sample::Index) -> std::ops::Range<usize> {
    let (a, b) = (a.index(len + 1), b.index(len + 1));
    a.min(b)..a.max(b)
}

// ---------------------------------------------------------------------
// Criterion 1: the piece table.
// ---------------------------------------------------------------------

fn table_covers(d: &Document, p: &Pieces) -> Result<(), TestCaseError> {
    let t = d.text.text();
    let all = all_pieces(d, p);
    prop_assert_eq!(all.len(), p.len());
    prop_assert_eq!(p.piece(d, p.len()), None);
    let mut next = 0;
    for (j, b) in d.blocks.iter().enumerate() {
        let (start, end) = (b.source.start.offset, b.source.end.offset);
        let r = p.of_block(j);
        prop_assert_eq!(
            r.start,
            next,
            "the pieces of block {} follow those before",
            j
        );
        prop_assert!(!r.is_empty(), "block {} has no piece", j);
        next = r.end;
        let own = &all[r.clone()];
        let line = &t[start..end];
        // Where the story cuts it, and nowhere else.
        let starts: Vec<usize> = own.iter().map(|piece| piece.bytes.start - start).collect();
        prop_assert_eq!(&starts, &expected_starts(line), "block {}", j);
        let cuts = boundaries(line);
        for &at in &starts {
            prop_assert!(
                cuts.binary_search(&at).is_ok(),
                "a cut at {} inside a grapheme",
                at
            );
        }
        // They cover the block exactly and in order.
        prop_assert_eq!(own[0].bytes.start, start);
        prop_assert_eq!(own[own.len() - 1].bytes.end, end);
        for pair in own.windows(2) {
            prop_assert_eq!(pair[0].bytes.end, pair[1].bytes.start);
        }
        for (k, piece) in own.iter().enumerate() {
            prop_assert_eq!(piece.block, j);
            prop_assert_eq!(piece.first, k == 0);
            prop_assert!(
                !piece.bytes.is_empty() || start == end,
                "an empty piece {:?} of block {}",
                &piece.bytes,
                j
            );
            prop_assert_eq!(Ok(piece.start), d.text.offset_to_pos(piece.bytes.start));
        }
    }
    prop_assert_eq!(next, p.len());
    // The piece of an offset: the last that starts at or before it.
    let piece_starts: Vec<usize> = all.iter().map(|piece| piece.bytes.start).collect();
    for o in (0..=t.len()).filter(|&o| t.is_char_boundary(o)) {
        let want = piece_starts.partition_point(|&s| s <= o).saturating_sub(1);
        prop_assert_eq!(p.of_offset(d, o), want, "offset {}", o);
    }
    Ok(())
}

/// A document of short lines, one of them maybe exactly `PIECE_BYTES`
/// long.
fn short_text() -> impl Strategy<Value = String> {
    (
        prop::collection::vec(short_line(), 1..12),
        prop::collection::vec(ending(), 12),
        any::<bool>(),
    )
        .prop_map(|(mut lines, endings, full)| {
            if full {
                lines.push("x".repeat(PIECE_BYTES));
            }
            let mut out = String::new();
            for (line, end) in lines.iter().zip(&endings) {
                out.push_str(line);
                out.push_str(end);
            }
            out
        })
}

proptest! {
    #![proptest_config(config(24))]

    #[test]
    fn the_pieces_cover_every_block_exactly_and_cut_at_grapheme_boundaries(
        t in long_text(PIECE_BYTES + 1),
        tokens in any::<bool>(),
        wrap in any::<bool>(),
    ) {
        let d = doc(&t, tokens);
        let p = pieces(&d, &options(wrap, 4, false));
        is_cut(&d, &p)?;
        table_covers(&d, &p)?;
    }

    #[test]
    fn a_document_with_no_long_line_has_one_piece_per_block(
        t in short_text(),
        tokens in any::<bool>(),
    ) {
        let d = doc(&t, tokens);
        let p = pieces(&d, &LayoutOptions::default());
        prop_assert_eq!(p.len(), d.blocks.len());
        let want: Vec<Piece> = d
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| Piece {
                block: i,
                bytes: b.source.start.offset..b.source.end.offset,
                start: b.source.start,
                first: true,
            })
            .collect();
        prop_assert_eq!(all_pieces(&d, &p), want);
        table_covers(&d, &p)?;
    }
}

// ---------------------------------------------------------------------
// Criterion 2: layout_pieces and heights_pieces.
// ---------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Case {
    text: String,
    tokens: bool,
    width: usize,
    wrap: bool,
    tab_width: usize,
    wide: bool,
}

fn case(min: usize) -> impl Strategy<Value = Case> {
    (
        long_text(min),
        any::<bool>(),
        any_width(),
        any::<bool>(),
        1usize..=8,
        any::<bool>(),
    )
        .prop_map(|(text, tokens, width, wrap, tab_width, wide)| Case {
            text,
            tokens,
            width,
            wrap,
            tab_width,
            wide,
        })
}

fn pieces_put_together(
    c: &Case,
    cuts: &[prop::sample::Index],
    windows: &[(prop::sample::Index, prop::sample::Index)],
) -> Result<(), TestCaseError> {
    let d = doc(&c.text, c.tokens);
    let o = options(c.wrap, c.tab_width, c.wide);
    let g = Glyphs::Unicode;
    let w = c.width;
    let p = pieces(&d, &o);
    is_cut(&d, &p)?;
    let full = layout(&d, w, &o, g);
    let n = p.len();
    let lay = |r: std::ops::Range<usize>, previous: Option<(&Layout, std::ops::Range<usize>)>| {
        layout_pieces(&d, &p, w, &o, g, r, previous)
    };
    // All of them at once.
    prop_assert_eq!(&lay(0..n, None), &full);
    // Any split, put together.
    let parts = split(n, cuts);
    let mut lines = Vec::new();
    let mut units = Vec::new();
    for r in &parts {
        let (l, u) = everything(&lay(r.clone(), None));
        lines.extend(l);
        units.extend(u);
    }
    let (want_lines, want_units) = everything(&full);
    prop_assert_eq!(lines, want_lines, "split {:?}", &parts);
    prop_assert_eq!(units, want_units, "split {:?}", &parts);
    // With a previous window to reuse: the split's neighbours, and any
    // two windows.
    let mut pairs: Vec<_> = parts
        .windows(2)
        .map(|w| (w[0].clone(), w[1].clone()))
        .collect();
    pairs.extend(parts.windows(2).map(|w| (w[1].clone(), w[0].clone())));
    for pair in windows.chunks(2) {
        if let [(a, b), (c, e)] = pair {
            pairs.push((range(n, *a, *b), range(n, *c, *e)));
        }
    }
    for (before, now) in pairs {
        let previous = lay(before.clone(), None);
        prop_assert_eq!(
            lay(now.clone(), Some((&previous, before.clone()))),
            lay(now.clone(), None),
            "{:?} after {:?}",
            now,
            before
        );
    }
    // Each piece of a cut line: the rows of its text alone, and one row
    // with wrapping off.
    for (i, piece) in all_pieces(&d, &p).iter().enumerate() {
        let one = lay(i..i + 1, None);
        if p.of_block(piece.block).len() > 1 {
            prop_assert_eq!(
                rows(&one, 0..one.lines.len(), 0),
                alone(&d, piece, w, &o, g),
                "piece {} {:?}",
                i,
                &piece.bytes
            );
            if !c.wrap {
                prop_assert_eq!(one.lines.len(), 1, "piece {}", i);
            }
        }
        let id = &d.blocks[piece.block].id;
        prop_assert!(one.lines.iter().all(|line| &line.block == id));
    }
    Ok(())
}

fn heights_measure_pieces(
    c: &Case,
    a: prop::sample::Index,
    b: prop::sample::Index,
) -> Result<(), TestCaseError> {
    let d = doc(&c.text, c.tokens);
    let o = options(c.wrap, c.tab_width, c.wide);
    let g = Glyphs::Unicode;
    let w = c.width;
    let p = pieces(&d, &o);
    is_cut(&d, &p)?;
    let n = p.len();
    let measured = heights_pieces(&d, &p, w, &o, g, 0..n);
    prop_assert_eq!(measured.len(), n);
    for (i, piece) in all_pieces(&d, &p).iter().enumerate() {
        let one = layout_pieces(&d, &p, w, &o, g, i..i + 1, None);
        let h = &measured[i];
        prop_assert_eq!(h.height, one.lines.len(), "piece {}", i);
        let widest = one
            .lines
            .iter()
            .map(|line| line_width(line, &o))
            .max()
            .unwrap_or(0);
        prop_assert_eq!(h.widest, widest, "piece {}", i);
        let first_text = one
            .lines
            .iter()
            .position(|line| line.runs.iter().any(|run| !run.text.is_empty()));
        prop_assert_eq!(
            h.first_text,
            first_text.filter(|_| piece.first),
            "piece {} (first {})",
            i,
            piece.first
        );
        prop_assert!(h.heading_starts.is_empty());
    }
    let r = range(n, a, b);
    prop_assert_eq!(
        heights_pieces(&d, &p, w, &o, g, r.clone()),
        measured[r].to_vec()
    );
    Ok(())
}

/// `measure_laid_out` of the layout of the pieces `a..b` is what
/// `heights_pieces` measures of them.
fn laid_out_measures_as_heights_pieces(
    c: &Case,
    a: prop::sample::Index,
    b: prop::sample::Index,
) -> Result<(), TestCaseError> {
    let d = doc(&c.text, c.tokens);
    let o = options(c.wrap, c.tab_width, c.wide);
    let g = Glyphs::Unicode;
    let w = c.width;
    let p = pieces(&d, &o);
    is_cut(&d, &p)?;
    let r = range(p.len(), a, b);
    let laid_out = layout_pieces(&d, &p, w, &o, g, r.clone(), None);
    prop_assert_eq!(
        measure_laid_out(&d, &p, &o, &laid_out, r.clone()),
        heights_pieces(&d, &p, w, &o, g, r)
    );
    Ok(())
}

proptest! {
    #![proptest_config(config(12))]

    #[test]
    fn the_layout_of_pieces_measures_as_heights_pieces(
        c in case(PIECE_BYTES + 1),
        a in any::<prop::sample::Index>(),
        b in any::<prop::sample::Index>(),
    ) {
        laid_out_measures_as_heights_pieces(&c, a, b)?;
    }

    #[test]
    fn layout_is_the_layouts_of_any_split_of_the_pieces_put_together(
        c in case(PIECE_BYTES + 1),
        cuts in prop::collection::vec(any::<prop::sample::Index>(), 0..5),
        windows in prop::collection::vec(any::<(prop::sample::Index, prop::sample::Index)>(), 0..4),
    ) {
        pieces_put_together(&c, &cuts, &windows)?;
    }

    #[test]
    fn heights_pieces_gives_each_piece_its_lines_widest_and_first_text(
        c in case(PIECE_BYTES + 1),
        a in any::<prop::sample::Index>(),
        b in any::<prop::sample::Index>(),
    ) {
        heights_measure_pieces(&c, a, b)?;
    }
}

// ---------------------------------------------------------------------
// Criterion 3: the map, on the whole layout and inside a line.
// ---------------------------------------------------------------------

/// No row is wider than the width when the layout wraps, but for a row
/// of a single grapheme wider than it (and zero-width ones after it).
fn rows_fit(l: &Layout, w: usize, o: &LayoutOptions) -> Result<(), TestCaseError> {
    for (i, line) in l.lines.iter().enumerate() {
        let visible = l.map.units(i).filter(|u| u.width > 0).count();
        let cells = line_width(line, o);
        prop_assert!(
            cells <= w || visible <= 1,
            "row {} is {} wide at {}",
            i,
            cells,
            w
        );
    }
    Ok(())
}

fn map_holds(c: &Case, end: prop::sample::Index) -> Result<(), TestCaseError> {
    let d = doc(&c.text, c.tokens);
    let o = options(c.wrap, c.tab_width, c.wide);
    let g = Glyphs::Unicode;
    let w = c.width;
    let p = pieces(&d, &o);
    is_cut(&d, &p)?;
    let all = all_pieces(&d, &p);
    // The whole layout.
    let full = layout(&d, w, &o, g);
    cells_round_trip(&d, &full)?;
    every_offset_maps_to_a_cell(&d, &full, 0..d.text.text().len() + 1)?;
    positions_are_the_stores(&d, &full)?;
    if c.wrap {
        rows_fit(&full, w, &o)?;
    }
    // A line of three pieces or more, and windows inside it.
    let long = (0..d.blocks.len()).find(|&j| p.of_block(j).len() >= 3);
    prop_assert!(long.is_some(), "a line longer than two pieces has three");
    let r = p.of_block(long.unwrap());
    let inside = r.start + 1..r.end - 1;
    let to = (inside.start + 1).max(end.index(p.len() + 1));
    for window in [inside.clone(), inside.start..to] {
        let l = layout_pieces(&d, &p, w, &o, g, window.clone(), None);
        prop_assert!(!l.lines.is_empty());
        cells_round_trip(&d, &l)?;
        positions_are_the_stores(&d, &l)?;
        let held = &all[window.clone()];
        let bytes = held[0].bytes.start..held[held.len() - 1].bytes.end;
        every_offset_maps_to_a_cell(&d, &l, bytes)?;
        if window == inside {
            shows_every_grapheme_once(&d, &l, held)?;
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(12))]

    #[test]
    fn the_map_round_trips_on_the_layout_and_on_a_window_inside_a_line(
        c in case(2 * PIECE_BYTES + 1),
        end in any::<prop::sample::Index>(),
    ) {
        map_holds(&c, end)?;
    }
}

// ---------------------------------------------------------------------
// Criterion 4: sanitising.
// ---------------------------------------------------------------------

proptest! {
    #![proptest_config(config(16))]

    #[test]
    fn run_text_is_sanitised_in_every_piece(c in case(PIECE_BYTES + 1)) {
        let d = doc(&c.text, c.tokens);
        let o = options(c.wrap, c.tab_width, c.wide);
        let p = pieces(&d, &o);
        is_cut(&d, &p)?;
        runs_are_sanitised(&layout(&d, c.width, &o, Glyphs::Unicode))?;
        for i in 0..p.len() {
            let one = layout_pieces(&d, &p, c.width, &o, Glyphs::Unicode, i..i + 1, None);
            runs_are_sanitised(&one)?;
        }
    }
}
