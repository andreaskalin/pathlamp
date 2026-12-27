//! A piece of a table has at most 512 rows, also where they have no cells
//! (release 5, large-tables-open). No parser gives such rows today: each has
//! one cell at least. The model has them, and by its cells and its source alone
//! a run of them would be one piece, however long, and a viewer would lay all of
//! it out to show a screen of it.

mod table_pieces_common;

use pathlamp_layout::{
    Glyphs, LayoutOptions, heights_pieces, layout, layout_pieces, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use std::ops::Range;
use table_pieces_common::{check_cut, each_alone, rows_shown};

const WIDTH: usize = 80;
const GLYPHS: Glyphs = Glyphs::Unicode;

/// A header of two cells, `above` rows of two, `none` rows without cells and
/// `below` rows of two.
fn document(above: usize, none: usize, below: usize) -> Document {
    let rows = above + none + below;
    let md = "| h | h |\n|---|---|\n".to_owned() + &"| a | b |\n".repeat(rows);
    let mut document = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    for row in &mut document.blocks[0].rows[above + 1..=above + none] {
        row.clear();
    }
    document
}

/// The rows of each piece, checked by the rule for any table; and all pieces
/// together, and their heights, are those of the whole.
fn rows(document: &Document) -> Vec<Range<usize>> {
    let options = LayoutOptions::default();
    let pieces = pieces_with_tables(document, WIDTH, &options, GLYPHS);
    let alone = each_alone(document, &pieces, WIDTH, &options, GLYPHS);
    let rows: Vec<_> = alone.iter().filter_map(rows_shown).collect();
    assert_eq!(check_cut(document, &pieces, 0, &rows), Ok(()));
    let all = 0..pieces.len();
    let whole = layout(document, WIDTH, &options, GLYPHS);
    let together = layout_pieces(
        document,
        &pieces,
        WIDTH,
        &options,
        GLYPHS,
        all.clone(),
        None,
    );
    assert_eq!(together, whole);
    let heights = heights_pieces(document, &pieces, WIDTH, &options, GLYPHS, all);
    let height: usize = heights.iter().map(|piece| piece.height).sum();
    assert_eq!(height, whole.lines.len());
    rows
}

#[test]
fn a_run_of_rows_without_cells_is_cut_after_512_rows() {
    assert_eq!(
        rows(&document(1, 1_300, 1)),
        [0..512, 512..1_024, 1_024..1_303]
    );
}

#[test]
fn rows_without_cells_count_as_rows_beside_others_that_count_as_cells() {
    // 201 rows of two cells are 402 cells, and 311 without fill the rows.
    assert_eq!(rows(&document(200, 600, 10)), [0..512, 512..811]);
    // 256 rows of two cells are 512: those without go with them.
    assert_eq!(rows(&document(255, 100, 200)), [0..356, 356..556]);
}
