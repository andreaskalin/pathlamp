//! A table whose records miss more than eight cells for each byte of the
//! file is not filled up: what each row holds then, and up to where every
//! row is filled up to the table's columns.

use pathlamp_model::{Block, BlockKind};
use pathlamp_source::parse_table;
use pathlamp_text::TextStore;

/// The one table of the CSV file `text`.
fn table(text: &str) -> Block {
    let mut doc = parse_table("t.csv", TextStore::from_bytes(text.as_bytes()));
    assert_eq!(doc.blocks.len(), 1);
    let table = doc.blocks.remove(0);
    assert!(matches!(table.kind, BlockKind::Table { .. }));
    table
}

/// A header of `columns` fields over `records`.
fn under_header(columns: usize, records: &str) -> String {
    format!("{}h\n{records}", "h,".repeat(columns - 1))
}

fn lengths(table: &Block) -> Vec<usize> {
    table.rows.iter().map(Vec::len).collect()
}

/// A row holds its cells up to the last field with text, at least one. A
/// field that is written and empty has a byte of its own, so a row may keep
/// the cells of those after its last text too, but none that are not written.
#[test]
fn a_row_that_is_not_filled_up_ends_with_what_is_written() {
    let records = format!("x\n,y\n\"\"\nx,,,,,,\n,,,,\n{}", "x\n".repeat(400));
    let table = table(&under_header(200, &records));
    let lengths = lengths(&table);
    assert_eq!(lengths[..4], [200, 1, 2, 1], "{:?}", &lengths[..6]);
    assert!((1..=7).contains(&lengths[4]), "`x,,,,,,`: {}", lengths[4]);
    assert!((1..=5).contains(&lengths[5]), "`,,,,`: {}", lengths[5]);
    assert!(lengths[6..].iter().all(|&cells| cells == 1));
    assert_eq!(table.rows[1][0][0].text, "x");
    assert!(table.rows[2][0].is_empty());
    assert_eq!(table.rows[2][1][0].text, "y");
    assert!(table.rows[3][0].is_empty());
    assert_eq!(table.rows[4][0][0].text, "x");
    let BlockKind::Table { alignments, widths } = &table.kind else {
        unreachable!();
    };
    assert_eq!((alignments.len(), widths.len()), (200, 200));
}

/// A record `x` of 41 columns misses 40 cells and has 2 bytes: the file of
/// 82 + 2n bytes reaches eight missing cells a byte at about 27 records.
#[test]
fn rows_are_filled_up_to_eight_missing_cells_a_byte() {
    let of = |records: usize| lengths(&table(&under_header(41, &"x\n".repeat(records))));
    // 1 000 cells missing from 132 bytes, under 8 a byte.
    let filled = of(25);
    assert!(filled.iter().all(|&cells| cells == 41), "{filled:?}");
    // 1 200 cells missing from 142 bytes, over 8 a byte.
    let written = of(30);
    assert_eq!(written[0], 41);
    assert!(written[1..].iter().all(|&cells| cells == 1), "{written:?}");
}
