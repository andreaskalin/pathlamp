//! The whole layout of a document in parts, for a caller that writes each
//! and drops it: only one is in memory at a time.
//!
//! A part is some pieces ([`crate::pieces_with_tables`]): blocks up to
//! [`crate::PIECE_BYTES`] of source or 256 of them, and each further
//! piece of a block that is cut alone.

use std::ops::Range;

use pathlamp_model::Document;

use crate::{Glyphs, Layout, LayoutOptions, PIECE_BYTES, layout_pieces, pieces_with_tables};

/// The most pieces of a part.
const PART_PIECES: usize = 256;

/// Lays `document` out as [`layout`](crate::layout) does, and calls `each` with the parts
/// of it in order, each with the bytes of the text that its pieces are
/// from. All their lines are those of the whole; a table's entry is in
/// every part that has rows of it.
pub fn layout_in_parts(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    mut each: impl FnMut(Layout, Range<usize>),
) {
    let pieces = pieces_with_tables(document, width, options, glyphs);
    let mut next = 0;
    while let Some(first) = pieces.piece(document, next) {
        let from = next;
        let mut bytes = first.bytes;
        next += 1;
        while first.first
            && next - from < PART_PIECES
            && let Some(piece) = pieces.piece(document, next)
            && piece.first
            && bytes.len() + piece.bytes.len() <= PIECE_BYTES
        {
            bytes = bytes.start.min(piece.bytes.start)..bytes.end.max(piece.bytes.end);
            next += 1;
        }
        let part = layout_pieces(document, &pieces, width, options, glyphs, from..next, None);
        each(part, bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout;
    use pathlamp_text::TextStore;

    /// The parts of `document`, which together have the lines of its layout
    /// and go on where the one before ends or further down.
    fn parts(document: &Document) -> Vec<(Layout, Range<usize>)> {
        let options = LayoutOptions::default();
        let mut parts = Vec::new();
        layout_in_parts(document, 80, &options, Glyphs::Unicode, |part, bytes| {
            parts.push((part, bytes));
        });
        let lines = parts.iter().flat_map(|(part, _)| &part.lines);
        let whole = layout(document, 80, &options, Glyphs::Unicode);
        assert!(lines.eq(&whole.lines));
        assert!(parts.iter().all(|(_, bytes)| bytes.start <= bytes.end));
        assert!(parts.windows(2).all(|two| two[0].1.end <= two[1].1.start));
        parts
    }

    fn markdown(md: &str) -> Document {
        pathlamp_markdown::parse("t.md", TextStore::from_bytes(md.as_bytes()))
    }

    fn lines(text: &str) -> Document {
        Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
    }

    #[test]
    fn each_further_piece_of_a_table_is_a_part() {
        let table = "| a | b |\n|---|---|\n".to_owned() + &"| x | y |\n".repeat(600);
        let parts = parts(&markdown(&format!("words\n\n{table}\nwords\n")));
        // 256 rows of two cells to a piece: with the words above it, two
        // pieces alone, and the words under it.
        let rows: Vec<_> = parts
            .iter()
            .map(|(part, _)| part.lines.iter().filter_map(|line| line.row).max())
            .collect();
        assert_eq!(rows, [Some(255), Some(511), Some(600), None]);
    }

    #[test]
    fn short_blocks_come_together_up_to_the_bytes_of_a_piece() {
        let parts = parts(&lines(&(("x".repeat(255)) + "\n").repeat(200)));
        assert!(parts.len() > 1);
        for (_, bytes) in &parts {
            assert!(bytes.len() <= PIECE_BYTES + 256, "{bytes:?}");
        }
        assert!(parts[0].1.len() > PIECE_BYTES / 2);
    }

    #[test]
    fn blocks_without_text_come_some_at_a_time() {
        let parts = parts(&lines(&"\n".repeat(2_000)));
        let most = parts.iter().map(|(part, _)| part.lines.len()).max();
        assert!(most <= Some(256), "{most:?}");
        assert!(parts.len() < 20, "{}", parts.len());
    }

    #[test]
    fn a_document_without_blocks_has_no_lines() {
        let parts = parts(&markdown(""));
        assert!(parts.iter().all(|(part, _)| part.lines.is_empty()));
    }
}
