//! What the tests of a table cut into pieces share (release 5,
//! table-rows-as-pieces): the rule for where a table is cut, read off the
//! pieces and their lines.

#![allow(dead_code)]

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, PIECE_BYTES, Pieces, layout_pieces};
use pathlamp_model::{Block, BlockKind, Document};
use std::ops::Range;

/// The most cells of a piece of a table of more than one row.
pub const PIECE_CELLS: usize = 512;

/// The most rows of a piece, for rows without cells.
pub const PIECE_ROWS: usize = 512;

/// Where the text of each row of `table` starts and ends; both are the end
/// of the row before for one without text.
pub fn row_sources(table: &Block) -> Vec<(usize, usize)> {
    let mut at = table.source.start.offset;
    let mut sources = Vec::new();
    for row in &table.rows {
        let mut spans = row.iter().flatten();
        let first = spans.next();
        let last = spans.last().or(first);
        if let (Some(first), Some(last)) = (first, last) {
            sources.push((first.source.start.offset, last.source.end.offset));
            at = last.source.end.offset;
        } else {
            sources.push((at, at));
        }
    }
    sources
}

/// The rows that the lines of `laid`, a piece of a table, show.
pub fn rows_shown(laid: &Layout) -> Option<Range<usize>> {
    let rows = || laid.lines.iter().filter_map(|line| line.row);
    Some(rows().min()?..rows().max()? + 1)
}

/// Checks the pieces of the top-level block `block`, a table, by the rows
/// that each of them shows, `rows`. A piece is consecutive rows of at most
/// [`PIECE_CELLS`] cells, [`PIECE_ROWS`] rows and [`PIECE_BYTES`] of source, or
/// a single row, and has as many as it can. Whether the source of a piece goes
/// to the end of its last row or to the start of the next one is left open. Its
/// place is that of its first row, and the table's start for the first piece.
pub fn check_cut(
    document: &Document,
    pieces: &Pieces,
    block: usize,
    rows: &[Range<usize>],
) -> Result<(), String> {
    let table = &document.blocks[block];
    assert!(matches!(table.kind, BlockKind::Table { .. }));
    let (first, end) = (table.source.start.offset, table.source.end.offset);
    let sources = row_sources(table);
    let of_block = pieces.of_block(block);
    if rows.len() != of_block.len() {
        return Err(format!("{} pieces show {rows:?}", of_block.len()));
    }
    let start_of = |k: usize| match rows.get(k) {
        Some(_) if k == 0 => first,
        Some(rows) => sources[rows.start].0,
        None => end,
    };
    let mut next = 0;
    for (k, (index, shown)) in of_block.zip(rows).enumerate() {
        let at = format!(
            "piece {k} of {} of block {block}, rows {shown:?}",
            rows.len()
        );
        if shown.start != next || shown.is_empty() {
            return Err(format!("{at}: row {next} is next"));
        }
        next = shown.end;
        let piece = pieces.piece(document, index).ok_or("no piece")?;
        let start = start_of(k);
        let want = (block, start..start_of(k + 1), k == 0);
        if (piece.block, piece.bytes.clone(), piece.first) != want {
            return Err(format!("{at}: {piece:?}, not {want:?}"));
        }
        if Ok(piece.start) != document.text.offset_to_pos(start) {
            return Err(format!("{at}: starts at {:?}", piece.start));
        }
        let cells = |rows: Range<usize>| table.rows[rows].iter().map(Vec::len).sum::<usize>();
        let (held, bytes) = (cells(shown.clone()), sources[shown.end - 1].1 - start);
        if shown.len() > 1 && (held > PIECE_CELLS || bytes > PIECE_BYTES) {
            return Err(format!("{at}: {held} cells and {bytes} bytes are too many"));
        }
        if shown.len() > PIECE_ROWS {
            return Err(format!("{at}: {} rows are too many", shown.len()));
        }
        if shown.end < table.rows.len() && shown.len() < PIECE_ROWS {
            let more = cells(shown.start..shown.end + 1);
            let further = sources.get(shown.end + 1).map_or(end, |row| row.0) - start;
            if more <= PIECE_CELLS && further <= PIECE_BYTES {
                return Err(format!(
                    "{at}: the next row fits, with {more} cells and {further} bytes"
                ));
            }
        }
    }
    if next != table.rows.len() {
        return Err(format!("{next} of {} rows are shown", table.rows.len()));
    }
    Ok(())
}

/// Each piece of `pieces` laid out alone.
pub fn each_alone(
    document: &Document,
    pieces: &Pieces,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Vec<Layout> {
    let alone = |i| layout_pieces(document, pieces, width, options, glyphs, i..i + 1, None);
    (0..pieces.len()).map(alone).collect()
}
