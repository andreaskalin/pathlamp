//! A table whose rows miss more than eight cells for each of its bytes has
//! only the cells that are written: what each row holds then, and up to
//! where every row is filled up to the table's columns.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::TextStore;

/// The one table of `md`.
fn table(md: &str) -> Block {
    let mut doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert_eq!(doc.blocks.len(), 1);
    let table = doc.blocks.remove(0);
    assert!(matches!(table.kind, BlockKind::Table { .. }));
    table
}

/// A header of `columns` cells, the last one empty, over `rows`.
fn under_header(columns: usize, rows: &str) -> String {
    format!(
        "{}| |\n{}|\n{rows}",
        "|h".repeat(columns - 1),
        "|-".repeat(columns)
    )
}

fn lengths(table: &Block) -> Vec<usize> {
    table.rows.iter().map(Vec::len).collect()
}

#[test]
fn a_row_ends_at_its_last_cell_with_text_and_the_header_is_whole() {
    let rows = format!("|x\n| | y | |\n| |\n{}", "|x\n".repeat(200));
    let table = table(&under_header(200, &rows));
    let lengths = lengths(&table);
    assert_eq!(lengths[..4], [200, 1, 2, 1]);
    assert!(lengths[4..].iter().all(|&cells| cells == 1));
    assert!(table.rows[2][0].is_empty());
    assert_eq!(table.rows[2][1][0].text, "y");
    let BlockKind::Table { alignments, widths } = &table.kind else {
        unreachable!();
    };
    assert_eq!((alignments.len(), widths.len()), (200, 200));
}

/// A row `|x` of 41 columns misses 40 cells and has 2 bytes and a line
/// ending: the table of 167 + 3n bytes reaches eight cells a byte between
/// 83 and 84 rows.
#[test]
fn rows_are_filled_up_to_eight_missing_cells_a_byte() {
    let of = |rows: usize| {
        let md = under_header(41, &"|x\n".repeat(rows));
        let missing = 40 * rows;
        (missing <= 8 * (md.len() - 1), lengths(&table(&md)))
    };
    let (within, filled) = of(83);
    assert!(within && filled.iter().all(|&cells| cells == 41));
    let (within, written) = of(84);
    assert!(!within && written[1..].iter().all(|&cells| cells == 1));
}
