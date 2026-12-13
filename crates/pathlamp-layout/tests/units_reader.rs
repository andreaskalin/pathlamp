//! `PositionMap::units`: the units of a layout line, in column order,
//! each with its first display column, its width in cells and the start
//! of its source range. A prefix (a list marker, a quote bar), a gutter,
//! padding and a table's separators show no source and are not units.
//! The reader adds a way to walk what `to_source` and `to_cell` already
//! say; it does not change them.

mod common;

use common::{doc, width};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, LineUnit, layout};
use proptest::prelude::*;

fn lay(md: &str, w: usize, code_line_numbers: bool) -> Layout {
    let options = LayoutOptions {
        code_line_numbers,
        ..LayoutOptions::default()
    };
    layout(&doc(md), w, &options, Glyphs::Unicode)
}

fn unit(col: usize, width: usize, offset: usize) -> LineUnit {
    LineUnit { col, width, offset }
}

fn units(l: &Layout, line: usize) -> Vec<LineUnit> {
    l.map.units(line).collect()
}

#[test]
fn plain_text_is_one_unit_per_character() {
    let l = lay("abc", 40, false);
    assert_eq!(
        units(&l, 0),
        vec![unit(0, 1, 0), unit(1, 1, 1), unit(2, 1, 2)]
    );
}

#[test]
fn a_wide_character_is_one_unit_of_two_cells_and_a_cluster_one_unit() {
    let l = lay("a日b e\u{301}x", 40, false);
    assert_eq!(
        units(&l, 0),
        vec![
            unit(0, 1, 0),
            unit(1, 2, 1),
            unit(3, 1, 4),
            unit(4, 1, 5),
            // `e` and its combining acute accent: one unit, three bytes.
            unit(5, 1, 6),
            unit(6, 1, 9),
        ]
    );
}

#[test]
fn markup_that_renders_nothing_has_no_unit() {
    let l = lay("x **b** y", 40, false);
    assert_eq!(
        units(&l, 0),
        vec![
            unit(0, 1, 0),
            unit(1, 1, 1),
            unit(2, 1, 4),
            unit(3, 1, 7),
            unit(4, 1, 8),
        ]
    );
}

#[test]
fn a_list_marker_is_not_a_unit() {
    let l = lay("- ab\n- cd", 40, false);
    assert_eq!(units(&l, 0), vec![unit(2, 1, 2), unit(3, 1, 3)]);
    assert_eq!(units(&l, 1), vec![unit(2, 1, 7), unit(3, 1, 8)]);
}

#[test]
fn the_gutter_and_the_padding_of_a_numbered_code_row_are_not_units() {
    let l = lay("```\nab\ncd\n```", 12, true);
    assert_eq!(units(&l, 1), vec![unit(4, 1, 4), unit(5, 1, 5)]);
    assert_eq!(units(&l, 2), vec![unit(4, 1, 7), unit(5, 1, 8)]);
}

#[test]
fn a_table_has_units_for_its_cell_text_only() {
    let l = lay("| a | b |\n|---|---|\n| 日 | c |", 40, false);
    assert_eq!(units(&l, 0), vec![unit(1, 1, 2), unit(6, 1, 6)]);
    assert_eq!(units(&l, 1), vec![], "the rule shows no source");
    assert_eq!(units(&l, 2), vec![unit(1, 2, 22), unit(6, 1, 28)]);
}

#[test]
fn a_wrapped_line_has_its_own_units_and_the_dropped_space_has_none() {
    let l = lay("aaaa bbbb cccc", 9, false);
    assert_eq!(l.lines.len(), 2);
    let first: Vec<usize> = units(&l, 0).iter().map(|u| u.offset).collect();
    assert_eq!(first, (0..9).collect::<Vec<_>>());
    assert_eq!(
        units(&l, 1),
        vec![
            unit(0, 1, 10),
            unit(1, 1, 11),
            unit(2, 1, 12),
            unit(3, 1, 13)
        ]
    );
}

#[test]
fn an_empty_line_and_a_line_that_does_not_exist_have_no_units() {
    let l = lay("a\n\nb", 40, false);
    assert_eq!(l.lines.len(), 3);
    assert_eq!(units(&l, 1), vec![]);
    assert_eq!(units(&l, 3), vec![]);
    assert_eq!(units(&l, 1000), vec![]);
}

#[test]
fn a_unit_starts_where_to_source_says_for_each_of_its_cells() {
    let l = lay("a日b e\u{301}x **y** z\n\n- 日 q", 40, false);
    let mut seen = 0;
    for (line, _) in l.lines.iter().enumerate() {
        for u in l.map.units(line).filter(|u| u.width > 0) {
            seen += 1;
            for col in u.col..u.col + u.width {
                assert_eq!(l.map.to_source(Cell { line, col }), Some(u.offset));
            }
        }
    }
    assert!(seen >= 10, "units were reported: {seen}");
}

fn word() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "alpha",
        "é",
        "日本",
        "e\u{301}x",
        "ab",
        "x",
        "**b**",
        "`c`",
    ])
}

fn words() -> impl Strategy<Value = String> {
    prop::collection::vec(word(), 1..8).prop_map(|w| w.join(" "))
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => words(),
        1 => words().prop_map(|w| format!("# {w}")),
        2 => prop::collection::vec(words(), 1..4)
            .prop_map(|items| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n")),
        2 => prop::collection::vec((word(), word()), 1..4).prop_map(|rows| {
            let mut table = String::from("| head a | head b |\n|---|---|");
            for (a, b) in rows {
                table.push_str(&format!("\n| {a} | {b} |"));
            }
            table
        }),
        2 => prop::collection::vec(words(), 1..4)
            .prop_map(|lines| format!("```text\n{}\n```", lines.join("\n"))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// The reader and `to_source` tell the same story about every line:
    /// units are in column order and do not overlap, the cells of a unit
    /// that has any all map to its offset, and a cell that maps to
    /// something lies in a unit with that offset.
    #[test]
    fn the_units_of_a_line_agree_with_to_source(
        blocks in prop::collection::vec(block(), 1..6),
        w in prop::sample::select(vec![12usize, 20, 33, 60]),
        numbers in any::<bool>(),
    ) {
        let md = blocks.join("\n\n");
        let l = lay(&md, w, numbers);
        for (line, shown) in l.lines.iter().enumerate() {
            let units = units(&l, line);
            for pair in units.windows(2) {
                prop_assert!(pair[0].col + pair[0].width <= pair[1].col, "{:?} in {:?}", pair, md);
            }
            for u in units.iter().filter(|u| u.width > 0) {
                for col in u.col..u.col + u.width {
                    prop_assert_eq!(l.map.to_source(Cell { line, col }), Some(u.offset));
                }
            }
            for col in 0..width(shown) {
                if let Some(offset) = l.map.to_source(Cell { line, col }) {
                    prop_assert!(
                        units.iter().any(|u| u.width > 0 && u.col <= col && col < u.col + u.width && u.offset == offset),
                        "cell {} of line {} maps to {} but no unit shows it in {:?}", col, line, offset, md
                    );
                }
            }
        }
    }
}
