//! A table cell is as wide as its graphemes: the padding, the column
//! rules and the source mapping all agree with the width the terminal
//! draws each grapheme cluster at.

mod common;

use common::{cells, doc, texts, width};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, TableStage, layout};

/// A base and a spacing mark that joins it into one cluster (U+1933,
/// U+11D93), the cluster the property test found.
const SPACING: &str = "\u{1933}\u{11D93}";
/// A base and a zero-width combining mark (e, acute accent).
const COMBINING: &str = "e\u{301}";

fn uni(md: &str, w: usize) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode)
}

/// The display column at which the first `rule` grapheme of `line`
/// starts, if it has one.
fn rule_column(line: &pathlamp_layout::Line, rule: &str) -> Option<usize> {
    cells(line)
        .into_iter()
        .find(|(_, g)| g == rule)
        .map(|(c, _)| c)
}

/// Every source offset maps to a cell on a line, at most at its end.
fn assert_offsets_map(md: &str, l: &Layout) {
    for o in (0..=md.len()).filter(|&o| md.is_char_boundary(o)) {
        let c = l
            .map
            .to_cell(o)
            .unwrap_or_else(|| panic!("offset {o} of {md:?} maps nowhere"));
        assert!(
            c.line < l.lines.len(),
            "offset {o}: line {} of {}",
            c.line,
            l.lines.len()
        );
        let w = width(&l.lines[c.line]);
        assert!(
            c.col <= w,
            "offset {o} of {md:?} maps to column {} of a line {w} wide: {:?}",
            c.col,
            texts(l)
        );
    }
}

/// Every line of the table is as wide as the first, and every column
/// rule `┼` / `│` is in the same column on every line that has one.
fn assert_aligned(l: &Layout) {
    let lines = &l.lines;
    let w0 = width(&lines[0]);
    for (i, line) in lines.iter().enumerate() {
        assert_eq!(width(line), w0, "line {i} of {:?}", texts(l));
    }
    for rule in ["│", "┼"] {
        let cols: Vec<usize> = lines.iter().filter_map(|x| rule_column(x, rule)).collect();
        assert!(
            cols.windows(2).all(|p| p[0] == p[1]),
            "{rule} columns {cols:?} in {:?}",
            texts(l)
        );
    }
}

#[test]
fn the_pinned_row_maps_every_offset_and_keeps_its_rule_in_the_header_column() {
    let md = "| a | b |\n|---|---|\nᤳ𑶓";
    for w in [1, 8, 80] {
        let l = uni(md, w);
        assert_offsets_map(md, &l);
        if w >= 8 {
            let header = rule_column(&l.lines[0], "│");
            let row = rule_column(l.lines.last().unwrap(), "│");
            assert!(header.is_some(), "width {w}: {:?}", texts(&l));
            assert_eq!(header, row, "width {w}: {:?}", texts(&l));
        }
    }
}

#[test]
fn a_cell_of_a_base_and_a_spacing_mark_is_padded_at_natural_width() {
    let md = format!("| head | b |\n|---|---|\n| {SPACING} | y |");
    let l = uni(&md, 80);
    assert_aligned(&l);
    assert_offsets_map(&md, &l);
}

#[test]
fn a_cell_of_a_base_and_a_combining_mark_is_padded_at_natural_width() {
    let md = format!("| head | b |\n|---|---|\n| {COMBINING} | y |");
    let l = uni(&md, 80);
    assert_aligned(&l);
    assert_offsets_map(&md, &l);
}

#[test]
fn a_cell_of_a_base_and_a_spacing_mark_is_padded_when_the_table_shrinks_and_wraps() {
    let md = format!(
        "| h | s |
|---|---|
| one {c} two {c} three {c} four {c} five {c} | {c} six |",
        c = SPACING
    );
    let l = uni(&md, 24);
    assert_eq!(l.tables[0].stage, TableStage::ShrinkWrap, "{:?}", texts(&l));
    assert!(l.lines.len() > 3, "the table wrapped: {:?}", texts(&l));
    assert_aligned(&l);
    assert_offsets_map(&md, &l);
}

#[test]
fn a_cell_of_a_base_and_a_combining_mark_is_padded_when_the_table_shrinks_and_wraps() {
    let md = format!(
        "| h | s |
|---|---|
| one {c} two {c} three {c} four {c} five {c} | {c} six |",
        c = COMBINING
    );
    let l = uni(&md, 24);
    assert_eq!(l.tables[0].stage, TableStage::ShrinkWrap, "{:?}", texts(&l));
    assert!(l.lines.len() > 3, "the table wrapped: {:?}", texts(&l));
    assert_aligned(&l);
    assert_offsets_map(&md, &l);
}
