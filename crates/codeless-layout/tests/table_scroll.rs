//! Over-wide tables: cascade stage 3, horizontal scroll.

mod common;

use codeless_layout::{FrozenRegion, Glyphs, Layout, LayoutOptions, TALL_ROW, TableStage, layout};
use common::{doc, texts, width};
use proptest::prelude::*;

fn uni(md: &str, w: usize) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode)
}

/// Floors 12 and 8 with separators need 22 cells.
const OVER_WIDE: &str = "| abcdefghijkl x | second col |\n|---|---|\n| c | d |";

#[test]
fn columns_that_cannot_meet_their_floor_scroll_in_lines_wider_than_the_width() {
    let l = uni(OVER_WIDE, 12);
    assert_eq!(l.tables.len(), 1);
    assert_eq!(l.tables[0].stage, TableStage::Scroll);
    let t = texts(&l);
    assert_eq!(t[0], " abcdefghijkl x │ second col ");
    assert_eq!(t[1], format!("{}┼{}", "─".repeat(16), "─".repeat(12)));
    assert_eq!(t[2], " c              │ d          ");
    assert!(l.lines.iter().all(|line| width(line) == 29));
}

#[test]
fn the_scrolled_table_marks_its_header_and_first_column_frozen() {
    let l = uni(OVER_WIDE, 12);
    assert_eq!(
        l.tables[0].frozen,
        Some(FrozenRegion {
            header_lines: 2,
            first_column_width: 17,
        })
    );
    let t = texts(&l);
    assert_eq!(t[0].chars().nth(16), Some('│'));
}

#[test]
fn a_single_column_table_freezes_no_separator() {
    let l = uni("| abcdefghijklmnopqrstuvwxyz |\n|---|\n| c |", 10);
    assert_eq!(l.tables[0].stage, TableStage::Scroll);
    assert_eq!(
        l.tables[0].frozen,
        Some(FrozenRegion {
            header_lines: 2,
            first_column_width: 28,
        })
    );
}

#[test]
fn other_stages_have_no_frozen_region() {
    let natural = uni("| a | b |\n|---|---|\n| c | d |", 80);
    assert_eq!(natural.tables[0].frozen, None);
    let md = "| one two three four five six seven | short |\n|---|---|\n| x | y |";
    let shrunk = uni(md, 30);
    assert_eq!(shrunk.tables[0].stage, TableStage::ShrinkWrap);
    assert_eq!(shrunk.tables[0].frozen, None);
}

fn long_cell(words: usize) -> String {
    format!(
        "| h | {} |\n|---|---|\n| x | y |",
        vec!["word"; words].join(" ")
    )
}

#[test]
fn a_row_taller_than_the_threshold_scrolls_though_the_floors_fit() {
    assert_eq!(TALL_ROW, 6);
    // Floors 1 and 8 fit at 15, leaving 9 cells: two words a line, so n
    // words take n/2 lines.
    let tall = uni(&long_cell(2 * (TALL_ROW + 1)), 15);
    assert_eq!(tall.tables[0].stage, TableStage::Scroll);
    assert!(tall.lines.iter().any(|l| width(l) > 15));
    let fits = uni(&long_cell(2 * TALL_ROW), 15);
    assert_eq!(fits.tables[0].stage, TableStage::ShrinkWrap);
    assert!(fits.lines.iter().all(|l| width(l) <= 15));
}

#[test]
fn a_scrolled_table_shows_every_cell_and_maps_it_to_the_source() {
    let md = "| `code` | **bold** longer text here |\n|---|---|\n| c | d |";
    let l = uni(md, 10);
    assert_eq!(l.tables[0].stage, TableStage::Scroll);
    let all = texts(&l).concat();
    for cell in ["code", "bold", "longer text here", "c", "d"] {
        assert!(all.contains(cell), "{cell}");
    }
    let at = md.find("bold").unwrap();
    let c = l.map.to_cell(at).expect("mapped");
    assert_eq!(c.line, 0);
    assert_eq!(l.map.to_source(c), Some(at));
}

#[test]
fn the_wide_tables_fixture_shows_every_cell() {
    let md = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/wide-tables.md"
    ))
    .unwrap();
    let l = uni(&md, 60);
    assert!(l.tables.iter().any(|t| t.stage == TableStage::Scroll));
    let all: String = texts(&l).concat().split_whitespace().collect();
    for cell in ["Cell1-10", "Cell2-10", "emoji"] {
        assert!(all.contains(cell), "{cell}");
    }
}

fn word() -> impl Strategy<Value = String> {
    prop_oneof![4 => "[a-z]{1,12}", 1 => "[a-z]{20,40}", 1 => "[日本語]{1,6}"]
}

proptest! {
    /// At any width, every table is laid out by a stage, its frozen
    /// region is set exactly when it scrolls, and no cell text is lost.
    #[test]
    fn scroll_is_marked_and_loses_no_text(
        rows in prop::collection::vec(prop::collection::vec(word(), 1..4), 1..4),
        w in 1usize..60,
    ) {
        let cols = rows.iter().map(Vec::len).max().unwrap();
        let line = |r: &Vec<String>| {
            let mut r = r.clone();
            r.resize(cols, String::new());
            format!("| {} |", r.join(" | "))
        };
        let mut md = vec![line(&rows[0]), format!("|{}", "---|".repeat(cols))];
        md.extend(rows[1..].iter().map(line));
        let l = uni(&md.join("\n"), w);
        prop_assert_eq!(l.tables.len(), 1);
        prop_assert_eq!(
            l.tables[0].stage == TableStage::Scroll,
            l.tables[0].frozen.is_some()
        );
        let shown = texts(&l)
            .concat()
            .chars()
            .filter(|c| !" │─┼".contains(*c))
            .count();
        let want = rows.concat().concat().chars().count();
        prop_assert_eq!(shown, want);
    }
}
