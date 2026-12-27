//! Large tables that stay tables, however the cells that tables miss are
//! limited (`table_parse_memory.rs`): what counts is the cells that are not
//! written, not the size.

use pathlamp_markdown::parse;
use pathlamp_model::BlockKind;
use pathlamp_text::TextStore;

/// A table of `columns` columns with `rows` body rows of `written` cells.
fn table(columns: usize, rows: usize, written: usize) -> String {
    let row = "|a".repeat(written) + "|\n";
    let (header, delimiter) = ("|h".repeat(columns), "|-".repeat(columns));
    format!("{header}|\n{delimiter}|\n{}", row.repeat(rows))
}

/// `md` is tables, each with `rows` body rows.
#[track_caller]
fn assert_tables(md: &str, tables: usize, rows: usize) {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert_eq!(doc.blocks.len(), tables);
    for block in &doc.blocks {
        assert!(matches!(block.kind, BlockKind::Table { .. }));
        assert_eq!(block.rows.len(), 1 + rows);
    }
}

#[test]
fn a_long_complete_table_is_a_table() {
    assert_tables(&table(60, 5_000, 60), 1, 5_000);
}

#[test]
fn a_wide_complete_table_is_a_table() {
    assert_tables(&table(200, 2_000, 200), 1, 2_000);
}

/// 999 cells are missing in each row: 499 500.
#[test]
fn a_table_that_misses_just_under_500_000_cells_is_a_table() {
    assert_tables(&table(1_000, 500, 1), 1, 500);
}

/// Complete tables do not add to what a document misses.
#[test]
fn tables_after_one_that_misses_nearly_all_are_tables() {
    let md = format!("{}\n{}", table(1_000, 500, 1), table(20, 500, 20));
    assert_tables(&md, 2, 500);
}
