//! Record view: one table row as field and value lines.

mod common;

use common::{doc, text, texts, width};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout_record};
use proptest::prelude::*;

const MD: &str = "| name | note |\n|---|---|\n| a | **bold** |\n| bb | second row |";

fn record(md: &str, row: usize, w: usize) -> Layout {
    let d = doc(md);
    layout_record(
        &d,
        &d.blocks[0].id,
        row,
        w,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    )
}

#[test]
fn a_row_is_one_line_per_column_led_by_its_header() {
    let l = record(MD, 1, 40);
    assert_eq!(texts(&l), vec!["name │ a", "note │ bold"]);
    let l = record(MD, 2, 40);
    assert_eq!(texts(&l), vec!["name │ bb", "note │ second row"]);
    assert!(l.tables.is_empty());
}

#[test]
fn a_value_keeps_its_inline_styling() {
    let l = record(MD, 1, 40);
    assert!(
        l.lines[1]
            .runs
            .iter()
            .any(|r| r.text == "bold" && r.class == "strong")
    );
}

#[test]
fn a_long_value_wraps_under_its_value_column() {
    let md = "| k | v |\n|---|---|\n| x | one two three four five |";
    let l = record(md, 1, 15);
    assert_eq!(
        texts(&l),
        vec!["k │ x", "v │ one two", "  │ three four", "  │ five"]
    );
}

#[test]
fn a_word_longer_than_the_width_breaks_instead_of_dropping() {
    let md = "| k |\n|---|\n| abcdefghij |";
    let t = texts(&record(md, 1, 8));
    assert_eq!(
        t.concat().replace([' ', '│'], "").replace('k', ""),
        "abcdefghij"
    );
}

#[test]
fn labels_are_padded_to_the_widest_header() {
    let md = "| id | description |\n|---|---|\n| 1 | x |";
    assert_eq!(
        texts(&record(md, 1, 40)),
        vec!["id          │ 1", "description │ x"]
    );
}

/// At widths of 1 to 3 the label column is one cell, and a wide grapheme
/// takes two: the column is widened to it, for every field.
#[test]
fn a_label_wider_than_its_column_widens_the_column_of_every_field() {
    let md = "| 界 | bc |\n|---|---|\n| x | y |";
    for w in [0, 1, 2, 3] {
        assert_eq!(
            texts(&record(md, 1, w)),
            vec!["界 │ x", "b  │ y", "c  │ "],
            "width {w}"
        );
    }
    // Nothing is widened where the label fits.
    assert_eq!(texts(&record(md, 1, 4)), vec!["界 │ x", "bc │ y"]);
}

#[test]
fn ascii_glyphs_use_a_pipe() {
    let d = doc(MD);
    let l = layout_record(
        &d,
        &d.blocks[0].id,
        1,
        40,
        &LayoutOptions::default(),
        Glyphs::Ascii,
    );
    assert_eq!(text(&l.lines[0]), "name | a");
}

#[test]
fn a_missing_row_or_block_gives_nothing() {
    assert!(record(MD, 9, 40).lines.is_empty());
    let d = doc("para\n\n| a |\n|---|\n| b |");
    let l = layout_record(
        &d,
        &d.blocks[0].id,
        1,
        40,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    assert!(l.lines.is_empty());
    let l = layout_record(
        &d,
        "nope",
        1,
        40,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    assert!(l.lines.is_empty());
}

#[test]
fn a_short_row_has_empty_fields() {
    let md = "| a | b | c |\n|---|---|---|\n| 1 |";
    assert_eq!(texts(&record(md, 1, 40)), vec!["a │ 1", "b │ ", "c │ "]);
}

#[test]
fn value_cells_map_to_their_source() {
    let l = record(MD, 1, 40);
    let d = doc(MD);
    let src = &d.text.text()[l.lines[0].source.start.offset..l.lines[0].source.end.offset];
    assert_eq!(src, "a");
}

proptest! {
    #[test]
    fn n_columns_make_n_fields_and_no_text_is_lost(
        cells in proptest::collection::vec("[a-z]{1,12}( [a-z]{1,12}){0,5}", 1..5),
        w in 1usize..40,
    ) {
        let n = cells.len();
        let heads = (0..n).map(|i| format!("h{i}")).collect::<Vec<_>>();
        let md = format!(
            "| {} |\n|{}\n| {} |",
            heads.join(" | "),
            "---|".repeat(n),
            cells.join(" | ")
        );
        let l = record(&md, 1, w);
        prop_assert!(l.lines.len() >= n);
        prop_assert_eq!(
            l.lines.iter().filter(|x| text(x).contains('│')).count() >= n,
            true
        );
        let all: String = texts(&l).concat().chars().filter(|c| c.is_alphabetic()).collect();
        let want: String = cells.concat().chars().filter(|c| c.is_alphabetic()).collect::<String>()
            + &heads.concat().chars().filter(|c| c.is_alphabetic()).collect::<String>();
        let mut a: Vec<char> = all.chars().collect();
        let mut b: Vec<char> = want.chars().collect();
        a.sort();
        b.sort();
        prop_assert_eq!(a, b);
        if w >= 8 {
            prop_assert!(l.lines.iter().all(|x| width(x) <= w.max(4)));
        }
    }
}
