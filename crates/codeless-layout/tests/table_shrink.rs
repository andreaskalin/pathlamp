//! Tables that shrink and wrap: cascade stage 2.

mod common;

use codeless_layout::{Glyphs, Layout, LayoutOptions, TableStage, layout};
use codeless_text::{WidthOptions, width_of};
use common::{doc, texts, width};
use proptest::prelude::*;

fn uni(md: &str, w: usize) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode)
}

/// The column widths of a laid-out table, read off its divider line.
fn column_widths(l: &Layout) -> Vec<usize> {
    let divider = texts(l)
        .into_iter()
        .find(|t| !t.is_empty() && t.chars().all(|c| c == '─' || c == '┼'))
        .expect("a divider line");
    divider.split('┼').map(|d| d.chars().count() - 2).collect()
}

fn stage(l: &Layout) -> Option<TableStage> {
    l.tables.first().map(|t| t.stage)
}

#[test]
fn a_table_too_wide_shrinks_its_columns_in_proportion() {
    let a = "a".repeat(10);
    let b = "b".repeat(5);
    let md = format!("| {a} {a} {a} {a} | {b} {b} {b} |\n|---|---|\n| x | y |");
    // Natural widths 43 and 17: 65 cells with separators. Room for
    // content at 35 is 30, split 43:17 as 21.5:8.5.
    let l = uni(&md, 35);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    let w = column_widths(&l);
    assert_eq!(w.iter().sum::<usize>(), 30);
    assert!(w[0] == 21 || w[0] == 22, "{w:?}");
    assert!(l.lines.iter().all(|line| width(line) == 35));
}

#[test]
fn cells_wrap_within_their_shrunk_column() {
    let md = "| one two three four five six seven | short |\n|---|---|\n| x | y |";
    let l = uni(md, 30);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    assert_eq!(column_widths(&l), vec![20, 5]);
    let t = texts(&l);
    assert_eq!(t[0], " one two three four   │ short ");
    assert_eq!(t[1], " five six seven       │       ");
    assert_eq!(t[2], format!("{}┼{}", "─".repeat(22), "─".repeat(7)));
    assert_eq!(t[3], " x                    │ y     ");
}

#[test]
fn alignment_pads_each_wrapped_line() {
    let md = "| h | one two three four five six seven |\n|--:|:-:|\n| x | y |";
    let l = uni(md, 22);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    let t = texts(&l);
    assert_eq!(t[0], " h │  one two three   ");
    assert_eq!(t[1], "   │  four five six   ");
    assert_eq!(t[2], "   │      seven       ");
    assert_eq!(t[3], format!("───┼{}", "─".repeat(18)));
    assert_eq!(t[4], " x │        y         ");
}

#[test]
fn a_short_column_keeps_its_floor_beside_a_long_token() {
    // glow issue 941: a short column collapsed to nothing beside a
    // column holding one very long unbreakable token.
    let token = "x".repeat(100);
    let md = format!("| name of thing | {token} |\n|---|---|\n| a | b |");
    let l = uni(&md, 40);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    let w = column_widths(&l);
    assert_eq!(w, vec![8, 27]);
    let all: String = texts(&l).concat();
    assert_eq!(all.matches('x').count(), 100);
    assert!(all.contains("name"));
}

#[test]
fn a_column_narrower_than_eight_is_never_shrunk() {
    let md = format!("| tiny | {} |\n|---|---|\n| a | b |", "w ".repeat(40));
    let l = uni(&md, 30);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    assert_eq!(column_widths(&l)[0], 4);
}

#[test]
fn the_floor_is_the_longest_token_when_longer_than_eight() {
    let md = "| abcdefghijkl x y z w v u t s r q | b |\n|---|---|\n| c | d |";
    // Floors 12 and 1, separators 5: the narrowest shrunk width is 18.
    let l = uni(md, 18);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    assert_eq!(column_widths(&l), vec![12, 1]);
    assert!(texts(&l)[0].contains("abcdefghijkl"));
    assert_eq!(stage(&uni(md, 17)), Some(TableStage::Scroll));
}

#[test]
fn the_floor_of_a_long_token_is_capped() {
    let token = "t".repeat(50);
    let md = format!("| {token} | b |\n|---|---|\n| c | d |");
    // The floor is capped at 20 cells, so the token breaks.
    let l = uni(&md, 26);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    assert_eq!(column_widths(&l), vec![20, 1]);
    assert_eq!(texts(&l).concat().matches('t').count(), 50);
    assert_eq!(stage(&uni(&md, 25)), Some(TableStage::Scroll));
}

#[test]
fn eight_cells_is_the_floor_of_short_words() {
    let md = format!("| {} | b |\n|---|---|\n| c | d |", "ab ".repeat(15));
    let l = uni(&md, 14);
    assert_eq!(stage(&l), Some(TableStage::ShrinkWrap));
    assert_eq!(column_widths(&l), vec![8, 1]);
    assert_eq!(stage(&uni(&md, 13)), Some(TableStage::Scroll));
}

#[test]
fn a_wrapped_row_maps_its_cells_to_the_source() {
    let md = "| one two three four five six seven | short |\n|---|---|\n| x | y |";
    let l = uni(md, 30);
    // "five" starts at byte 21 and is shown on the second line.
    let c = l.map.to_cell(21).expect("mapped");
    assert_eq!((c.line, c.col), (1, 1));
    assert_eq!(l.map.to_source(c), Some(21));
}

/// The display width of `s`.
fn cells(s: &str) -> usize {
    width_of(s, WidthOptions::default())
}

/// The floor of a column: the oracle of the rule in the story.
fn floor(column: &[String]) -> usize {
    let natural = column.iter().map(|c| cells(c)).max().unwrap_or(0);
    let token = column
        .iter()
        .flat_map(|c| c.split(' '))
        .map(cells)
        .max()
        .unwrap_or(0);
    natural.min(token.clamp(8, 20))
}

fn word() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => "[a-z]{1,12}",
        1 => "[a-z]{20,40}",
        1 => "[日本語]{1,6}",
    ]
}

fn cell() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 0..6).prop_map(|w| w.join(" "))
}

fn table() -> impl Strategy<Value = Vec<Vec<String>>> {
    (1usize..5)
        .prop_flat_map(|cols| prop::collection::vec(prop::collection::vec(cell(), cols), 1..5))
}

fn markdown(rows: &[Vec<String>]) -> String {
    let line = |r: &Vec<String>| format!("| {} |", r.join(" | "));
    let mut out = vec![line(&rows[0])];
    out.push(format!("|{}", "---|".repeat(rows[0].len())));
    out.extend(rows[1..].iter().map(line));
    out.join("\n")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// At any width from the narrowest floor-respecting one up, the table
    /// is laid out by a stage, no line of a table that does not scroll is
    /// wider than the width, and every
    /// column shows all of its cells' text, in order.
    #[test]
    fn no_cell_text_is_lost(rows in table(), extra in 0usize..40) {
        let cols = rows[0].len();
        let column = |c: usize| rows.iter().map(|r| r[c].clone()).collect::<Vec<_>>();
        let min = (0..cols).map(|c| floor(&column(c)) + 3).sum::<usize>() - 1;
        let w = min + extra;
        let l = uni(&markdown(&rows), w);
        prop_assert_eq!(l.tables.len(), 1, "at {}", w);
        let scrolled = l.tables[0].stage == TableStage::Scroll;
        let mut shown = vec![String::new(); cols];
        for t in texts(&l) {
            prop_assert!(scrolled || cells(&t) <= w, "{:?} at {}", t, w);
            if t.chars().all(|c| c == '─' || c == '┼') {
                continue;
            }
            for (c, part) in t.split('│').enumerate() {
                shown[c].push_str(part);
            }
        }
        for (c, got) in shown.iter().enumerate() {
            let want: String = column(c).concat().split(' ').collect();
            let got: String = got.split(' ').collect();
            prop_assert_eq!(got, want, "column {} at {}", c, w);
        }
    }
}
