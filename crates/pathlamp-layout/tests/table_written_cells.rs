//! A row that has fewer cells in the model than its table has columns, as
//! the rows of a table that misses very many cells, ends where its last cell
//! ends, in every stage and in the record view.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, LayoutOptions, TableStage, layout, layout_record, line_width};
use pathlamp_text::AmbiguousWidth;

/// A table of `columns` columns over the rows `| | y |` and `|x`, and then so
/// many rows `x` that the parser leaves their missing cells out. The first
/// column's header is `first`.
fn table(columns: usize, first: &str) -> String {
    format!(
        "|{first}{}\n{}\n| | y |\n|x\n{}",
        "|h".repeat(columns - 1),
        "|-".repeat(columns),
        "x\n".repeat(1000)
    )
}

#[track_caller]
fn laid(md: &str, width: usize, stage: TableStage) -> Vec<String> {
    let laid = layout(&doc(md), width, &LayoutOptions::default(), Glyphs::Unicode);
    let stages: Vec<TableStage> = laid.tables.iter().map(|t| t.stage).collect();
    assert_eq!(stages, [stage]);
    texts(&laid)
}

#[test]
fn a_row_ends_after_its_last_cell_at_natural_width() {
    let lines = laid(&table(20, "h"), 80, TableStage::Natural);
    assert_eq!(lines.len(), 1004);
    assert_eq!(lines[0], format!(" h {}", "│ h ".repeat(19)));
    assert_eq!(lines[1], format!("───{}", "┼───".repeat(19)));
    assert_eq!(lines[2], "   │ y ");
    assert!(lines[3..].iter().all(|line| line == " x "));
}

#[test]
fn a_row_ends_after_its_last_cell_in_a_table_that_scrolls() {
    let lines = laid(&table(40, "head"), 80, TableStage::Scroll);
    assert_eq!(lines[0], format!(" head {}", "│ h ".repeat(39)));
    assert_eq!(lines[2], "      │ y ");
    assert!(lines[3..].iter().all(|line| line == " x    "));
}

#[test]
fn a_row_ends_after_its_last_cell_in_a_table_that_wraps() {
    let lines = laid(&table(18, "some words here"), 80, TableStage::ShrinkWrap);
    assert_eq!(lines[0], format!(" some words {}", "│ h ".repeat(17)));
    assert_eq!(lines[1], format!(" here       {}", "│   ".repeat(17)));
    assert_eq!(lines[3], "            │ y ");
    assert!(lines[4..].iter().all(|line| line == " x          "));
}

#[test]
fn the_record_of_such_a_row_has_every_field() {
    let record = layout_record(
        &doc(&table(20, "h")),
        "b1",
        2,
        40,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    let mut expected = vec!["h │ x"];
    expected.resize(20, "h │ ");
    assert_eq!(texts(&record), expected);
}

/// The table's own width is its header's in every stage, in containers and
/// with bars of two cells, whatever its rows are.
#[test]
fn a_table_is_as_wide_as_its_header_and_divider() {
    let mut wide = LayoutOptions::default();
    wide.width.ambiguous = AmbiguousWidth::Wide;
    let quoted = "> - | a | long words in a cell |\n>   |---|---|\n>   | b |\n";
    for md in [
        &table(20, "h"),
        &table(40, "head"),
        quoted,
        "| a |\n|---|\n",
    ] {
        for (at, options) in [(80, LayoutOptions::default()), (24, wide.clone())] {
            let laid = layout(&doc(md), at, &options, Glyphs::Unicode);
            let [table] = laid.tables.as_slice() else {
                panic!("{} tables", laid.tables.len());
            };
            let header = laid.lines.iter().filter(|line| line.row == Some(0));
            let widths: Vec<usize> = header.map(|line| line_width(line, &options)).collect();
            assert!(widths.len() >= 2);
            assert_eq!(widths, vec![table.width; widths.len()], "{:?}", table.stage);
        }
    }
}
