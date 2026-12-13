//! Tables at natural width: cascade stage 1.

mod common;

use common::{doc, text, texts, width};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, TableStage, layout};

fn at(md: &str, w: usize, glyphs: Glyphs) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), glyphs)
}

fn uni(md: &str, w: usize) -> Layout {
    at(md, w, Glyphs::Unicode)
}

#[test]
fn a_fitting_table_has_padded_cells_and_bar_separators() {
    let l = uni("| a | bb |\n|---|---|\n| ccc | d |", 80);
    assert_eq!(texts(&l)[0], " a   │ bb ");
    assert_eq!(texts(&l)[2], " ccc │ d  ");
}

#[test]
fn one_divider_sits_under_the_header_only() {
    let l = uni("| a | bb |\n|---|---|\n| c | d |\n| e | f |", 80);
    let t = texts(&l);
    assert_eq!(t.len(), 4);
    assert_eq!(t[1], "───┼────");
    assert_eq!(t.iter().filter(|s| s.contains('─')).count(), 1);
}

#[test]
fn alignment_decides_the_padding_position() {
    let l = uni(
        "| l | c | r | n |\n|:--|:-:|--:|---|\n| aaaaa | bbbbb | ccccc | ddddd |\n| x | y | z | w |\n| xx | yy | zz | ww |",
        80,
    );
    let t = texts(&l);
    assert_eq!(t[3], " x     │   y   │     z │ w     ");
    assert_eq!(t[4], " xx    │  yy   │    zz │ ww    ");
    assert_eq!(t[0], " l     │   c   │     r │ n     ");
}

#[test]
fn emphasis_in_a_cell_is_a_styled_run() {
    let l = uni("| a | b |\n|---|---|\n| **bold** | `c` |", 80);
    let row = &l.lines[2];
    assert_eq!(text(row), " bold │ c ");
    assert!(
        row.runs
            .iter()
            .any(|r| r.text == "bold" && r.class == "strong")
    );
    assert!(
        row.runs
            .iter()
            .any(|r| r.text == "c" && r.class == "code.inline")
    );
    assert!(!text(row).contains('*'));
}

#[test]
fn ascii_glyphs_use_only_bars_dashes_and_plus() {
    let l = at("| a | bb |\n|---|---|\n| c | d |", 80, Glyphs::Ascii);
    assert_eq!(texts(&l), vec![" a | bb ", "---+----", " c | d  "]);
}

#[test]
fn wide_characters_are_measured_in_cells() {
    let l = uni("| 日本 | b |\n|---|---|\n| x | y |", 80);
    let t = texts(&l);
    assert_eq!(width(&l.lines[0]), width(&l.lines[2]));
    assert_eq!(width(&l.lines[0]), width(&l.lines[1]));
    assert_eq!(t[2], " x    │ y ");
}

#[test]
fn a_table_that_just_fits_is_natural_and_one_column_less_is_not() {
    let md = "| a | b |\n|---|---|\n| c | d |";
    let l = uni(md, 7);
    assert_eq!(l.tables.len(), 1);
    assert_eq!(l.tables[0].stage, TableStage::Natural);
    assert_eq!(l.tables[0].block, "b1");
    assert_eq!(width(&l.lines[0]), 7);
    assert_eq!(uni(md, 6).tables[0].stage, TableStage::Scroll);
}

#[test]
fn the_width_left_by_a_container_counts() {
    let md = "> | a | b |\n> |---|---|\n> | c | d |";
    assert_eq!(uni(md, 9).tables.len(), 1);
    assert_eq!(uni(md, 8).tables[0].stage, TableStage::Scroll);
}

#[test]
fn rows_map_to_their_source_and_padding_maps_to_nothing() {
    let md = "| a | b |\n|---|---|\n| c | d |";
    let l = uni(md, 80);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 0 }), None);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 1 }), Some(2));
    assert_eq!(l.map.to_source(Cell { line: 0, col: 3 }), None);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 5 }), Some(6));
    assert_eq!(l.map.to_source(Cell { line: 2, col: 1 }), Some(22));
    assert_eq!(l.map.to_source(Cell { line: 1, col: 2 }), None);
    assert!(l.lines.iter().all(|x| x.block == "b1"));
}

#[test]
fn an_empty_cell_and_a_short_row_keep_the_columns() {
    let l = uni("| a | b | c |\n|---|---|---|\n| | x |", 80);
    assert_eq!(texts(&l)[2], "   │ x │   ");
}

#[test]
fn the_stage_survives_incremental_reuse() {
    let d = doc("| a | b |\n|---|---|\n| c | d |\n\ntext");
    let o = LayoutOptions::default();
    let full = layout(&d, 80, &o, Glyphs::Unicode);
    let again = pathlamp_layout::layout_blocks(
        &d,
        80,
        &o,
        Glyphs::Unicode,
        Some(&full),
        &["b2".to_string()],
    );
    assert_eq!(again.tables, full.tables);
    assert_eq!(again.tables.len(), 1);
}

#[test]
fn a_line_says_the_table_row_it_shows_and_the_divider_the_header() {
    let l = uni("intro\n\n| a | b |\n|---|---|\n| c | d |\n| e | f |", 80);
    let rows: Vec<_> = l.lines.iter().map(|line| line.row).collect();
    assert_eq!(rows, [None, None, Some(0), Some(0), Some(1), Some(2)]);
}

#[test]
fn every_line_of_a_wrapped_row_says_that_row() {
    let md = "| head one | head two |\n|---|---|\n| aaa bbb ccc ddd eee | x |\n| y | z |";
    let l = uni(md, 24);
    let rows: Vec<_> = l.lines.iter().map(|line| line.row.unwrap()).collect();
    assert!(rows.len() > 4, "the second row wraps: {:?}", texts(&l));
    let mut once = rows.clone();
    once.dedup();
    assert_eq!(once, [0, 1, 2]);
    assert!(rows.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn only_the_first_line_of_a_wrapped_row_covers_the_row_in_the_source() {
    let md = "| head one | head two |\n|---|---|\n| aaa bbb ccc ddd eee | x |\n| y | z |";
    let l = uni(md, 24);
    let row: Vec<_> = l.lines.iter().filter(|line| line.row == Some(1)).collect();
    assert!(row.len() > 1, "the row wraps: {:?}", texts(&l));
    let first = row[0].source;
    assert_eq!(first.start.offset, md.find("aaa").unwrap());
    assert!(first.end.offset > first.start.offset);
    for line in &row[1..] {
        assert_eq!(line.source.start.offset, first.end.offset);
        assert_eq!(line.source.end.offset, first.end.offset);
    }
}
