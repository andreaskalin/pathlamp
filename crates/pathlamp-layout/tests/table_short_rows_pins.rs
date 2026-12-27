//! Ordinary tables, with rows that are short of cells or have too many, are
//! laid out to the row and the place as they were before tables of very many
//! missing cells were bounded.

mod common;

use common::{doc, texts, width};
use pathlamp_layout::{Cell, Glyphs, LayoutOptions, TableStage, layout};

/// A drawn line, the source it shows, and for each of its columns the
/// character of the source there, `.` where there is none.
type Drawn = (&'static str, (usize, usize), &'static str);

#[track_caller]
fn assert_drawn(md: &str, at_width: usize, stage: TableStage, expected: &[Drawn]) {
    let laid = layout(
        &doc(md),
        at_width,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    let found: Vec<(String, (usize, usize), String)> = texts(&laid)
        .into_iter()
        .zip(&laid.lines)
        .enumerate()
        .map(|(line, (text, drawn))| {
            let places = (0..width(drawn))
                .map(|col| {
                    let at = laid.map.to_source(Cell { line, col });
                    at.map_or('.', |at| md[at..].chars().next().unwrap())
                })
                .collect();
            let source = (drawn.source.start.offset, drawn.source.end.offset);
            (text, source, places)
        })
        .collect();
    let expected: Vec<(String, (usize, usize), String)> = expected
        .iter()
        .map(|&(text, source, places)| (text.to_string(), source, places.to_string()))
        .collect();
    assert_eq!(found, expected);
    let stages: Vec<TableStage> = laid.tables.iter().map(|t| t.stage).collect();
    assert_eq!(stages, [stage]);
}

#[test]
fn short_long_and_empty_rows_with_alignments_and_wide_characters() {
    let md = "| a | bb | c |\n|:--|:-:|--:|\n| one | two | three |\n| x |\n| | y |\n\
              | 日本 | 語 | z | extra |\n";
    assert_drawn(
        md,
        80,
        TableStage::Natural,
        &[
            (" a    │ bb  │     c ", (2, 12), ".a......bb........c."),
            ("──────┼─────┼───────", (12, 31), "...................."),
            (" one  │ two │ three ", (31, 48), ".one....two...three."),
            (" x    │     │       ", (53, 54), ".x.................."),
            ("      │  y  │       ", (61, 62), ".........y.........."),
            (
                " 日本 │ 語  │     z ",
                (67, 83),
                ".日日本本...語語........z.",
            ),
        ],
    );
}

#[test]
fn short_rows_of_a_table_that_wraps() {
    let md = "| a | bb | c |\n|---|---|---|\n| a rather long cell of several words here |\n\
              | x | and another long cell that wraps too |\n";
    assert_drawn(
        md,
        40,
        TableStage::ShrinkWrap,
        &[
            (
                " a                │ bb              │ c ",
                (2, 12),
                ".a..................bb................c.",
            ),
            (
                "──────────────────┼─────────────────┼───",
                (12, 31),
                "........................................",
            ),
            (
                " a rather long    │                 │   ",
                (31, 71),
                ".a rather long..........................",
            ),
            (
                " cell of several  │                 │   ",
                (71, 71),
                ".cell of several........................",
            ),
            (
                " words here       │                 │   ",
                (71, 71),
                ".words here.............................",
            ),
            (
                " x                │ and another     │   ",
                (76, 116),
                ".x..................and another.........",
            ),
            (
                "                  │ long cell that  │   ",
                (116, 116),
                "....................long cell that......",
            ),
            (
                "                  │ wraps too       │   ",
                (116, 116),
                "....................wraps too...........",
            ),
        ],
    );
}

#[test]
fn short_rows_in_a_quote_with_crlf() {
    let md = "> | k | l |\r\n> |--:|---|\r\n> | m |\r\n> | | n |\r\n";
    assert_drawn(
        md,
        80,
        TableStage::Natural,
        &[
            ("│  k │ l ", (4, 9), "...k...l."),
            ("│ ───┼───", (9, 30), "........."),
            ("│  m │   ", (30, 31), "...m....."),
            ("│    │ n ", (41, 42), ".......n."),
        ],
    );
}

/// Thirty columns over a hundred rows of one cell is an ordinary table: all
/// its bars are drawn.
#[test]
fn many_short_rows_under_thirty_columns_keep_every_bar() {
    let md = format!(
        "{}\n{}\n{}",
        "|h".repeat(30),
        "|-".repeat(30),
        "|x\n".repeat(100)
    );
    let laid = layout(&doc(&md), 80, &LayoutOptions::default(), Glyphs::Unicode);
    let lines = texts(&laid);
    assert_eq!(lines.len(), 102);
    let row = format!(" x {}", "│   ".repeat(29));
    assert!(
        lines[2..].iter().all(|line| *line == row),
        "{:?}",
        lines.last()
    );
}
