//! With ambiguous characters drawn two cells wide a table's bars are two
//! cells each, and the table is fitted, frozen and shown as records with
//! that width. Widths are measured by `line_width` with the options the
//! layout got.

mod common;

use common::{doc, texts};
use pathlamp_layout::{
    BlockMode, Glyphs, Layout, LayoutOptions, Line, TableStage, layout, layout_record, line_width,
};
use pathlamp_text::{AmbiguousWidth, graphemes, width_of};
use proptest::prelude::*;

fn options(wide: bool) -> LayoutOptions {
    let mut o = LayoutOptions::default();
    if wide {
        o.width.ambiguous = AmbiguousWidth::Wide;
    }
    o
}

fn lay(md: &str, w: usize, o: &LayoutOptions, glyphs: Glyphs) -> Layout {
    layout(&doc(md), w, o, glyphs)
}

fn shown(l: &Layout, o: &LayoutOptions) -> Vec<(usize, String)> {
    let widths = l.lines.iter().map(|x| line_width(x, o));
    widths.zip(texts(l)).collect()
}

fn fits(l: &Layout, w: usize, o: &LayoutOptions) -> bool {
    l.lines.iter().all(|x| line_width(x, o) <= w)
}

/// Pieces a cell is made of: plain, wide, ambiguous and combining.
const ATOMS: &[&str] = &[
    "a",
    "bc",
    "word",
    "longerword",
    " ",
    "±",
    "°·",
    "α",
    "—",
    "“x”",
    "界",
    "界面",
    "😀",
    "e\u{301}",
    "\u{301}",
    "±\u{301}",
];

fn cell() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(ATOMS), 0..6).prop_map(|a| a.concat())
}

/// A table of `columns` columns: a header and up to three rows.
fn table(columns: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    columns.prop_flat_map(|n| {
        let row = move || prop::collection::vec(cell(), n);
        let align = prop::sample::select(&["---", ":---", "---:", ":---:"][..]);
        (
            row(),
            prop::collection::vec(align, n),
            prop::collection::vec(row(), 0..4),
        )
            .prop_map(|(head, aligns, rows)| {
                let line = |r: &[String]| format!("| {} |", r.join(" | "));
                let mut md = vec![line(&head), format!("|{}|", aligns.join("|"))];
                md.extend(rows.iter().map(|r| line(r)));
                md.join("\n")
            })
    })
}

fn glyphs() -> impl Strategy<Value = Glyphs> {
    prop_oneof![
        Just(Glyphs::Unicode),
        Just(Glyphs::Basic),
        Just(Glyphs::Ascii)
    ]
}

/// The table alone, in a quote, or in a list item.
fn contained(md: &str, container: usize) -> String {
    let indented = |first: &str, rest: &str| {
        let lines: Vec<String> = md
            .lines()
            .enumerate()
            .map(|(i, l)| format!("{}{l}", if i == 0 { first } else { rest }))
            .collect();
        lines.join("\n")
    };
    match container {
        0 => md.to_string(),
        1 => indented("> ", "> "),
        _ => indented("- ", "  "),
    }
}

/// The id of the first table of the document `md`.
fn table_id(md: &str) -> String {
    let l = lay(md, 80, &options(false), Glyphs::Unicode);
    l.tables[0].block.clone()
}

/// The table's lines in `l`: not the blank lines or other blocks'.
fn table_lines(l: &Layout) -> Vec<&Line> {
    let id = &l.tables[0].block;
    l.lines.iter().filter(|x| &x.block == id).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    /// Natural and shrink-and-wrap, chosen by the width or forced by the
    /// block's mode: no line is wider than the width. A table whose
    /// floors do not fit is in the scroll stage, which is not checked.
    #[test]
    fn a_table_that_does_not_scroll_is_not_wider_than_the_width(
        md in table(1..5),
        w in 1usize..=80,
        g in glyphs(),
        container in 0usize..3,
        forced_wrap in any::<bool>(),
    ) {
        let md = contained(&md, container);
        let mut o = options(true);
        if forced_wrap {
            o.block_modes.insert(table_id(&md), BlockMode::Wrap);
        }
        let l = lay(&md, w, &o, g);
        prop_assume!(!l.tables.is_empty());
        if l.tables[0].stage != TableStage::Scroll {
            for line in table_lines(&l) {
                prop_assert!(
                    line_width(line, &o) <= w,
                    "{:?} at width {w}: {:?}", l.tables[0].stage, shown(&l, &o)
                );
            }
        }
    }

    /// The frozen first column of a scrolled table is the cells up to the
    /// end of the first bar, on every line, at both widths: a client that
    /// keeps them while it scrolls the rest sideways keeps the whole bar
    /// and nothing of the next column.
    #[test]
    fn the_frozen_first_column_ends_where_its_bar_ends(
        md in table(2..5),
        w in 1usize..=60,
        g in glyphs(),
        wide in any::<bool>(),
        forced in any::<bool>(),
    ) {
        let mut o = options(wide);
        if forced {
            o.block_modes.insert(table_id(&md), BlockMode::Scroll);
        }
        let l = lay(&md, w, &o, g);
        if l.tables[0].stage == TableStage::Scroll {
            let frozen = l.tables[0].frozen.expect("a scrolled table").first_column_width;
            let (bar, cross) = if g == Glyphs::Ascii { ("|", "+") } else { ("│", "┼") };
            for line in &l.lines {
                prop_assert_eq!(
                    first_bar_end(line, bar, cross, &o),
                    Some(frozen),
                    "{:?}", shown(&l, &o)
                );
            }
        }
    }

    /// No line of the record view is wider than the width, from the least
    /// width that gives the label, the two-cell bar with its spaces and
    /// the value a cell each (6), unless the value on it is a single
    /// grapheme (one wider than the cells left to it), and then the label
    /// column is no wider than leaves the value a cell, or than the one
    /// grapheme that widens it.
    #[test]
    fn a_record_is_not_wider_than_the_width(
        md in table(1..5),
        w in 6usize..=60,
        g in prop_oneof![Just(Glyphs::Unicode), Just(Glyphs::Basic)],
        row in 0usize..4,
    ) {
        let o = options(true);
        let d = doc(&md);
        let rows = d.blocks[0].rows.len();
        let l = layout_record(&d, &d.blocks[0].id, row % rows, w, &o, g);
        let widest_header = d.blocks[0].rows[0]
            .iter()
            .flatten()
            .flat_map(|span| graphemes(&span.text))
            .map(|g| width_of(g, o.width))
            .max()
            .unwrap_or(0);
        for line in &l.lines {
            if line_width(line, &o) <= w {
                continue;
            }
            let (label, value) = field(line, &o);
            let value_graphemes = value
                .iter()
                .flat_map(|t| graphemes(t))
                .filter(|g| width_of(g, o.width) > 0)
                .count();
            prop_assert!(
                value_graphemes <= 1 && label <= (w - 5).max(widest_header),
                "width {w}: {:?}", shown(&l, &o)
            );
        }
    }

    /// The bar of a record is in one column on every line with ambiguous
    /// characters wide too, and no text is lost.
    #[test]
    fn a_record_keeps_its_bar_in_one_column(
        md in table(1..5),
        w in 1usize..=40,
        row in 0usize..4,
    ) {
        let o = options(true);
        let d = doc(&md);
        let rows = d.blocks[0].rows.len();
        let l = layout_record(&d, &d.blocks[0].id, row % rows, w, &o, Glyphs::Unicode);
        let columns: Vec<Option<usize>> = l
            .lines
            .iter()
            .map(|x| first_bar_end(x, "│", "┼", &o))
            .collect();
        prop_assert!(
            columns.iter().all(|c| c.is_some() && c == &columns[0]),
            "{:?}", shown(&l, &o)
        );
    }
}

/// The column after the line's first separator: a `table.border` run that
/// is the bar, or the first crossing of the divider.
fn first_bar_end(line: &Line, bar: &str, cross: &str, o: &LayoutOptions) -> Option<usize> {
    let mut col = 0;
    for run in &line.runs {
        if run.class == "table.border" {
            if run.text == bar {
                return Some(col + width_of(bar, o.width));
            }
            if let Some(at) = run.text.find(cross) {
                return Some(col + width_of(&run.text[..at + cross.len()], o.width));
            }
        }
        col += width_of(&run.text, o.width);
    }
    None
}

/// Of a record's line, the cells of the label column and the value's
/// runs: what is before the space and bar, and after the bar and space.
fn field<'a>(line: &'a Line, o: &LayoutOptions) -> (usize, Vec<&'a str>) {
    let bar = line
        .runs
        .iter()
        .position(|r| r.class == "table.border")
        .expect("a bar");
    let before: usize = line
        .runs
        .iter()
        .take(bar)
        .map(|r| width_of(&r.text, o.width))
        .sum();
    let value = line.runs.iter().skip(bar + 2).map(|r| r.text.as_str());
    (before - 1, value.collect())
}

/// ` ab │ cd ` is 4 + 4 cells and a bar of 2: it fits at 10, and at 9
/// the two columns of two cells and their padding do not.
#[test]
fn a_two_column_table_fits_at_ten_cells_and_scrolls_at_nine() {
    let md = "| ab | cd |\n|----|----|\n| e | f |";
    let o = options(true);
    let at_ten = lay(md, 10, &o, Glyphs::Unicode);
    assert_eq!(at_ten.tables[0].stage, TableStage::Natural);
    assert!(fits(&at_ten, 10, &o), "{:?}", shown(&at_ten, &o));
    let at_nine = lay(md, 9, &o, Glyphs::Unicode);
    assert_eq!(
        at_nine.tables[0].stage,
        TableStage::Scroll,
        "{:?}",
        shown(&at_nine, &o)
    );
}

/// Floors 12 and 8, four cells of padding and a bar of 2 need 26.
#[test]
fn the_floors_count_the_bar_by_its_cells() {
    let md = "| abcdefghijkl x | second col |\n|---|---|\n| c | d |";
    let o = options(true);
    let at = lay(md, 26, &o, Glyphs::Unicode);
    assert_eq!(at.tables[0].stage, TableStage::ShrinkWrap);
    assert!(fits(&at, 26, &o), "{:?}", shown(&at, &o));
    let under = lay(md, 25, &o, Glyphs::Unicode);
    assert_eq!(
        under.tables[0].stage,
        TableStage::Scroll,
        "{:?}",
        shown(&under, &o)
    );
}

#[test]
fn a_scrolled_table_freezes_its_whole_two_cell_bar() {
    let o = options(true);
    let l = lay("| ab | cd |\n|---|---|\n| e | f |", 4, &o, Glyphs::Unicode);
    // " ab " is four cells and "│" two.
    let frozen = l.tables[0].frozen.expect("scrolled");
    assert_eq!(frozen.first_column_width, 6);
}

#[test]
fn a_record_wraps_its_value_in_the_cells_the_two_cell_bar_leaves() {
    let md = "| k | v |\n|---|---|\n| x | abcdefghijklmnopqrstuvwxyz |";
    let d = doc(md);
    let o = options(true);
    let l = layout_record(&d, &d.blocks[0].id, 1, 15, &o, Glyphs::Unicode);
    assert!(fits(&l, 15, &o), "{:?}", shown(&l, &o));
}
