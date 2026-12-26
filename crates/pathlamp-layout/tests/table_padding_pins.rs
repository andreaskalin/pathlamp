//! Ordinary tables with a cell of some hundred columns, wider than the
//! screen, are laid out to the row: every row padded to every column, the
//! bars in one column and the divider as wide as the rows.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Cell, FrozenRegion, Glyphs, Layout, LayoutOptions, TableStage, layout};

/// The rows under the header: enough for the padding to be many times the
/// text of the table.
const ROWS: usize = 20;

/// 239 columns.
fn wide() -> String {
    ["abcdefghi"; 24].join(" ")
}

/// A short column, a centred one of [`wide`] and a right aligned one.
fn table(header: &str) -> String {
    let rows = "| alpha | mid | 7 |\n".repeat(ROWS - 1);
    format!("| key | {header} | n |\n|:--|:-:|--:|\n{rows}| beta | seven | 12345 |\n")
}

/// The cells of the lines of [`table`] that are not the divider.
fn rows_of(header: &str) -> Vec<[String; 3]> {
    let row = |k: &str, w: &str, n: &str| [k.to_string(), w.to_string(), n.to_string()];
    let mut rows = vec![row("key", header, "n")];
    rows.extend(std::iter::repeat_n(row("alpha", "mid", "7"), ROWS - 1));
    rows.push(row("beta", "seven", "12345"));
    rows
}

/// A row with its cells in columns of 5, `width` and 5, `.` for every
/// column that is not the cell's.
fn places([k, w, n]: &[String; 3], width: usize) -> String {
    format!(".{k:.<5}...{w:.^width$}...{n:.>5}.")
}

fn lay(md: &str, width: usize) -> Layout {
    layout(&doc(md), width, &LayoutOptions::default(), Glyphs::Unicode)
}

#[track_caller]
fn assert_rows(md: &str, at_width: usize, stage: TableStage) {
    let width = wide().len();
    let laid = lay(md, at_width);
    let rows = rows_of(&wide());
    let mut expected: Vec<String> = rows
        .iter()
        .map(|[k, w, n]| format!(" {k:<5} │ {w:^width$} │ {n:>5} "))
        .collect();
    let rule = |n| "─".repeat(n);
    expected.insert(1, format!("{}┼{}┼{}", rule(7), rule(width + 2), rule(7)));
    assert_eq!(texts(&laid), expected);
    assert_eq!(laid.tables.len(), 1);
    assert_eq!(laid.tables[0].stage, stage);
    assert_eq!(laid.tables[0].width, width + 18);
    let frozen = (stage == TableStage::Scroll).then_some(FrozenRegion {
        header_lines: 2,
        first_column_width: 8,
    });
    assert_eq!(laid.tables[0].frozen, frozen);
}

#[test]
fn a_wide_table_that_fits_is_padded_to_every_column() {
    assert_rows(&table(&wide()), 300, TableStage::Natural);
}

#[test]
fn a_wide_table_that_scrolls_is_padded_to_every_column() {
    // A header of 24 words is too tall a row once it is wrapped.
    assert_rows(&table(&wide()), 40, TableStage::Scroll);
}

#[test]
fn the_padding_of_a_wide_table_shows_no_source_and_keeps_its_class() {
    let md = table(&wide());
    let laid = lay(&md, 40);
    let mut rows: Vec<String> = rows_of(&wide())
        .iter()
        .map(|row| places(row, wide().len()))
        .collect();
    rows.insert(1, ".".repeat(rows[0].len()));
    let found: Vec<String> = (0..laid.lines.len())
        .map(|line| {
            (0..rows[0].len())
                .map(|col| {
                    let at = laid.map.to_source(Cell { line, col });
                    at.map_or('.', |at| md[at..].chars().next().unwrap())
                })
                .collect()
        })
        .collect();
    assert_eq!(found, rows);
    for (index, line) in laid.lines.iter().enumerate() {
        for run in &line.runs {
            let border = index == 1 || run.text == "│";
            let class = if border { "table.border" } else { "text" };
            assert_eq!(run.class, class, "line {index}: {:?}", run.text);
        }
    }
}

#[test]
fn a_wide_table_in_a_quote_with_wide_characters_and_ascii_glyphs() {
    let long = ["日本語"; 30].join(" ");
    let md = format!("> | {long} | b |\n> |--:|---|\n> | 語 | y |\n> |  | z |\n");
    let laid = layout(&doc(&md), 40, &LayoutOptions::default(), Glyphs::Ascii);
    // 30 words of 6 columns and the spaces between them.
    let width = 209;
    assert_eq!(
        texts(&laid),
        [
            format!("|  {long} | b "),
            format!("| {}+---", "-".repeat(width + 2)),
            format!("|  {}語 | y ", " ".repeat(width - 2)),
            format!("|  {} | z ", " ".repeat(width)),
        ]
    );
    assert_eq!(laid.tables[0].stage, TableStage::Scroll);
}
