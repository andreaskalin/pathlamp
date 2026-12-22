//! A laid-out table keeps its column rules in line: whatever the cells
//! hold (marks that join the padding or the rule before them, wide
//! characters, styled spans) and whichever stage the width gives, every
//! line is as wide as the others and every rule is in the same column.
//!
//! The renderer draws each style run on its own, so a line and a rule's
//! column are measured per run, as `line_width` does.
//!
//! No stage makes a line legitimately wider or narrower than the
//! others (`table.rs`: lines of the divider and of body rows are as wide
//! as the whole table, also in the scroll stage), so there is no
//! exception. Only the record view's lines differ in width, since the
//! value is not padded; there the rule's column is compared.
//!
//! The reader's Ambiguous-wide option is part of the property: the
//! borders `│ ─ ┼` are two cells each then, and the divider is still as
//! wide as the rows.

mod common;

use common::doc;
use pathlamp_layout::{
    Glyphs, Layout, LayoutOptions, Line, TableStage, layout, layout_record, line_width,
};
use pathlamp_text::{AmbiguousWidth, grapheme_width, graphemes, width_of};
use proptest::prelude::*;

/// Pieces a cell is made of: marks that join the grapheme before them
/// (also the padding or the rule before the cell), prepended marks, wide
/// characters, emoji, plain words, escaped pipes.
const ATOMS: &[&str] = &[
    "a",
    "bc",
    "word",
    " ",
    "x y",
    "e\u{301}",
    "\u{301}",
    "\u{9cb}",
    "\u{1933}\u{11D93}",
    "\u{1b164}",
    "\u{600}",
    "\u{600}\u{600}",
    "\u{600}a",
    "\u{200d}",
    "界",
    "界面",
    "😀",
    "👨\u{200d}👩\u{200d}👧",
    "🇸🇪",
    "\\|",
];

#[derive(Debug, Clone, Copy)]
enum Style {
    Plain,
    Code,
    Strong,
    Emphasis,
}

fn piece() -> impl Strategy<Value = String> {
    (
        prop_oneof![
            Just(Style::Plain),
            Just(Style::Code),
            Just(Style::Strong),
            Just(Style::Emphasis)
        ],
        prop::collection::vec(prop::sample::select(ATOMS), 1..4),
    )
        .prop_map(|(style, atoms)| {
            let text = atoms.concat();
            match style {
                Style::Plain => text,
                Style::Code => format!("`{text}`"),
                Style::Strong => format!("**{text}**"),
                Style::Emphasis => format!("*{text}*"),
            }
        })
}

/// A cell: no piece at all (an empty cell) up to three.
fn cell() -> impl Strategy<Value = String> {
    prop::collection::vec(piece(), 0..4).prop_map(|p| p.concat())
}

#[derive(Debug, Clone)]
struct Table {
    md: String,
    columns: usize,
    rows: usize,
}

fn table() -> impl Strategy<Value = Table> {
    (1usize..5, 0usize..4).prop_flat_map(|(columns, body)| {
        let row = || prop::collection::vec(cell(), columns);
        (
            row(),
            prop::collection::vec(
                prop::sample::select(&["---", ":---", "---:", ":---:"][..]),
                columns,
            ),
            prop::collection::vec(row(), body),
        )
            .prop_map(move |(header, aligns, rows)| {
                let line = |cells: &[String]| format!("| {} |", cells.join(" | "));
                let mut md = line(&header);
                md.push('\n');
                md.push_str(&format!("|{}|", aligns.join("|")));
                for r in &rows {
                    md.push('\n');
                    md.push_str(&line(r));
                }
                Table {
                    md,
                    columns,
                    rows: rows.len() + 1,
                }
            })
    })
}

/// Widths that give the natural stage, the shrink-and-wrap stage and
/// the scroll stage to tables of one to four columns of such cells.
const WIDTHS: &[usize] = &[1, 6, 10, 16, 24, 40, 80, 400];

/// The widths for the record view: at 1 to 3 its label column is one cell,
/// narrower than a wide grapheme of a label, and is widened to it.
const RECORD_WIDTHS: &[usize] = &[1, 2, 3, 6, 10, 16, 24, 40, 80, 400];

fn glyphs() -> impl Strategy<Value = Glyphs> {
    prop_oneof![
        Just(Glyphs::Unicode),
        Just(Glyphs::Basic),
        Just(Glyphs::Ascii)
    ]
}

/// The column rules of a line: the columns, counted from its start with
/// each run measured on its own, at which a `table.border` run is the
/// rule `bar` or holds the crossing `cross`. A rule inside a cell's text
/// has another class and is not one.
fn rules(line: &Line, bar: &str, cross: &str, options: &LayoutOptions) -> Vec<usize> {
    let mut col = 0;
    let mut out = Vec::new();
    for run in &line.runs {
        if run.class == "table.border" {
            if run.text == bar {
                out.push(col);
            }
            let mut at = col;
            for g in graphemes(&run.text) {
                if g == cross {
                    out.push(at);
                }
                at += grapheme_width(g, options.width);
            }
        }
        col += width_of(&run.text, options.width);
    }
    out
}

fn options(ambiguous_wide: bool) -> LayoutOptions {
    let mut options = LayoutOptions::default();
    if ambiguous_wide {
        options.width.ambiguous = AmbiguousWidth::Wide;
    }
    options
}

fn marks(glyphs: Glyphs) -> (&'static str, &'static str) {
    match glyphs {
        Glyphs::Unicode | Glyphs::Basic => ("│", "┼"),
        Glyphs::Ascii => ("|", "+"),
    }
}

fn shown(l: &Layout) -> Vec<String> {
    l.lines.iter().map(common::text).collect()
}

/// Every line as wide as the first by `line_width`, and every rule at the
/// columns of the divider's crossings.
fn aligned(
    t: &Table,
    l: &Layout,
    glyphs: Glyphs,
    options: &LayoutOptions,
) -> Result<(), TestCaseError> {
    let (bar, cross) = marks(glyphs);
    let first = line_width(&l.lines[0], options);
    let divider = rules(&l.lines[1], bar, cross, options);
    prop_assert_eq!(
        divider.len(),
        t.columns - 1,
        "crossings of the divider: {:?}",
        shown(l)
    );
    for (i, line) in l.lines.iter().enumerate() {
        prop_assert_eq!(
            line_width(line, options),
            first,
            "line {} is not as wide as line 0 in {:?}",
            i,
            shown(l)
        );
        prop_assert_eq!(
            rules(line, bar, cross, options),
            divider.clone(),
            "line {} has its rules elsewhere than the divider in {:?}",
            i,
            shown(l)
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn every_line_of_a_table_is_as_wide_with_its_rules_in_line(
        t in table(),
        w in prop::sample::select(WIDTHS),
        glyphs in glyphs(),
        ambiguous_wide in any::<bool>(),
    ) {
        let options = options(ambiguous_wide);
        let l = layout(&doc(&t.md), w, &options, glyphs);
        prop_assert_eq!(l.tables.len(), 1, "{:?}", shown(&l));
        aligned(&t, &l, glyphs, &options)?;
    }

    /// The record view of a row has no padding after the value, so its
    /// lines differ in width; its one rule per line is in the same
    /// column on every line.
    #[test]
    fn the_rule_of_a_record_is_in_one_column_on_every_line(
        t in table(),
        w in prop::sample::select(RECORD_WIDTHS),
        glyphs in glyphs(),
        row in 0usize..4,
    ) {
        let options = LayoutOptions::default();
        let d = doc(&t.md);
        let row = row % t.rows;
        let l = layout_record(&d, &d.blocks[0].id, row, w, &options, glyphs);
        let (bar, cross) = marks(glyphs);
        let all: Vec<Vec<usize>> = l.lines.iter().map(|x| rules(x, bar, cross, &options)).collect();
        prop_assert!(
            all.iter().all(|r| r.len() == 1 && r == &all[0]),
            "rules {:?} in {:?}", all, shown(&l)
        );
    }
}

/// The widths of `WIDTHS` reach every stage, for a table of the kinds
/// above, so the property covers the cascade.
#[test]
fn the_widths_of_the_property_reach_every_stage() {
    let md = "| head one | head two | head three |\n|---|---|---|\n\
              | some words in a cell | more words in this one | and a third cell |";
    let stages: Vec<TableStage> = WIDTHS
        .iter()
        .map(|&w| layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode).tables[0].stage)
        .collect();
    for stage in [
        TableStage::Natural,
        TableStage::ShrinkWrap,
        TableStage::Scroll,
    ] {
        assert!(stages.contains(&stage), "{stage:?} not in {stages:?}");
    }
}

fn pinned(md: &str, w: usize, glyphs: Glyphs) -> Layout {
    let l = layout(&doc(md), w, &LayoutOptions::default(), glyphs);
    let t = Table {
        md: md.to_string(),
        columns: 2,
        rows: 2,
    };
    aligned(&t, &l, glyphs, &LayoutOptions::default()).unwrap_or_else(|e| panic!("{e}"));
    l
}

/// The minimal case: a cell of a base and a spacing mark (U+1933
/// U+11D93) is 2 cells wide drawn alone, and was padded for 1, the
/// width it has after the padding space before it.
#[test]
fn a_cell_that_starts_with_a_cluster_joining_a_space_is_padded_for_its_width() {
    pinned(
        "| head | b |\n|---|---|\n| \u{1933}\u{11D93} | y |",
        80,
        Glyphs::Unicode,
    );
}

#[test]
fn a_cell_that_starts_with_a_cluster_joining_a_space_is_padded_when_the_table_wraps() {
    pinned(
        "| h | s |\n|---|---|\n| one \u{1933}\u{11D93} two \u{1933}\u{11D93} three | \u{1933}\u{11D93} six |",
        24,
        Glyphs::Unicode,
    );
}

/// The divider's width and the first row's, with ambiguous characters
/// wide, and the divider's characters.
fn divider_and_row(md: &str) -> (usize, usize, String) {
    let options = options(true);
    let l = layout(&doc(md), 80, &options, Glyphs::Unicode);
    (
        line_width(&l.lines[1], &options),
        line_width(&l.lines[0], &options),
        common::text(&l.lines[1]),
    )
}

fn only_rule_glyphs(divider: &str) {
    assert!(
        divider.chars().all(|c| matches!(c, '─' | '┼' | ' ')),
        "{divider:?}"
    );
}

/// The smallest case: the row is three cells wide and the divider was
/// six, made of `w + 2` rules of two cells each.
#[test]
fn the_divider_of_a_one_cell_column_is_as_wide_as_the_row_with_ambiguous_wide() {
    let (divider, row, shown) = divider_and_row("| a |\n|---|");
    assert_eq!(divider, row, "{shown:?}");
    only_rule_glyphs(&shown);
}

/// A column of an odd width: two-cell rules cannot fill it alone.
#[test]
fn the_divider_of_an_odd_width_column_is_as_wide_as_the_row_with_ambiguous_wide() {
    let (divider, row, shown) = divider_and_row("| abc | de |\n|---|---|\n| f | ghi |");
    assert_eq!(divider, row, "{shown:?}");
    only_rule_glyphs(&shown);
}
