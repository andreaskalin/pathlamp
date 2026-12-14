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

use pathlamp_layout::{LayoutOptions, PIECE_BYTES, Piece, Pieces, pieces};
use pathlamp_model::Document;
use pieces_common::{
    all_pieces, boundaries, config, doc, ending, expected_starts, long_text, options, short_line,
};
use proptest::prelude::*;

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
