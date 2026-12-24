//! `PositionMap::sources`: the source some columns of a line show, as
//! `to_source` has it cell by cell, without a visit to each.

mod common;

use common::doc;
use pathlamp_layout::{Cell, Glyphs, LayoutOptions, layout};
use proptest::prelude::*;

/// Markdown of whole pieces, among them what no cell shows, what several
/// cells show, and characters of one to four bytes.
fn markdown() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "ab",
        "ab",
        "cde ",
        " ",
        "**",
        "`",
        "\\*",
        "&copy;",
        "&fjlig;",
        "<b>",
        "\t",
        "é",
        "e\u{301}",
        "日本",
        "👨\u{200d}👩\u{200d}👧",
        "\u{200b}",
        "\x1b",
        "[x](y)",
        "\n",
        "\n\n",
        "> ",
        "- ",
        "\n```\na\tb\n```\n",
        "\n| a | 日 |\n|---|---|\n| é | `b` |\n",
    ]);
    prop::collection::vec(piece, 0..25).prop_map(|pieces| pieces.concat())
}

#[test]
fn the_source_is_cut_at_the_columns_in_plain_text() {
    let text = "a plain line of text\n";
    let laid = layout(&doc(text), 80, &LayoutOptions::default(), Glyphs::Unicode);

    let shown = |cols| {
        let sources = laid.map.sources(0, cols);
        sources.map(|source| &text[source]).collect::<Vec<_>>()
    };
    assert_eq!(shown(2..7), ["plain"]);
    assert_eq!(shown(16..90), ["text"]);
    assert_eq!(shown(20..90), [""; 0]);
    assert_eq!(laid.map.sources(9, 0..5).count(), 0, "no such line");
}

proptest! {
    #[test]
    fn the_sources_of_some_columns_hold_what_their_cells_show_and_no_other_cell(
        md in markdown(),
        at in 1..40_usize,
        cols in (0..40_usize, 1..12_usize),
    ) {
        let laid = layout(&doc(&md), at, &LayoutOptions::default(), Glyphs::Unicode);
        let cols = cols.0..cols.0 + cols.1;
        for line in 0..laid.lines.len() {
            let sources: Vec<_> = laid.map.sources(line, cols.clone()).collect();
            let shown = |col| laid.map.to_source(Cell { line, col });

            for offset in cols.clone().filter_map(shown).filter(|&at| at < md.len()) {
                let held = sources.iter().any(|source| source.contains(&offset));
                prop_assert!(held, "{offset} is not in {sources:?}");
            }
            for source in &sources {
                prop_assert!(md.get(source.clone()).is_some(), "{source:?} is no text");
            }
            for unit in laid.map.units(line).filter(|unit| unit.width > 0) {
                let outside = unit.col + unit.width <= cols.start || unit.col >= cols.end;
                let again = cols.clone().filter_map(shown).any(|at| at == unit.offset);
                let held = sources.iter().any(|source| source.start == unit.offset);
                prop_assert!(!outside || again || !held, "{unit:?} is in {sources:?}");
            }
        }
    }
}
