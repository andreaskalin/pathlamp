//! Per-block overrides of how a table or a code block is fitted.

mod common;

use codeless_layout::{
    BlockMode, Glyphs, Layout, LayoutOptions, TableStage, layout, layout_blocks,
};
use common::{doc, text, width};
use proptest::prelude::*;

const TABLE: &str = "| name | description |\n|---|---|\n| alpha | a rather long description that wraps inside a shrunk column |";
const CODE: &str =
    "```\nlet very_long_line = compute(argument_one, argument_two, argument_three);\n```";

fn with(mode: BlockMode, id: &str) -> LayoutOptions {
    let mut o = LayoutOptions::default();
    o.block_modes.insert(id.to_string(), mode);
    o
}

fn lay(md: &str, w: usize, o: &LayoutOptions) -> Layout {
    layout(&doc(md), w, o, Glyphs::Unicode)
}

/// The letters of the layout, in any order: a wrapped table spreads a
/// cell over lines, so only the multiset is the same.
fn letters(l: &Layout) -> Vec<char> {
    let mut all: Vec<char> = l
        .lines
        .iter()
        .flat_map(|x| text(x).chars().collect::<Vec<_>>())
        .filter(|c| c.is_alphanumeric())
        .collect();
    all.sort_unstable();
    all
}

#[test]
fn no_entry_is_the_default_layout() {
    let mut o = LayoutOptions::default();
    o.block_modes.insert("b9".to_string(), BlockMode::Scroll);
    assert_eq!(
        lay(TABLE, 30, &o),
        lay(TABLE, 30, &LayoutOptions::default())
    );
    assert_eq!(lay(CODE, 30, &o), lay(CODE, 30, &LayoutOptions::default()));
}

#[test]
fn a_table_forced_to_scroll_is_in_the_scroll_stage_with_frozen_regions() {
    let auto = lay(TABLE, 30, &LayoutOptions::default());
    assert_eq!(auto.tables[0].stage, TableStage::ShrinkWrap);
    let l = lay(TABLE, 30, &with(BlockMode::Scroll, "b1"));
    assert_eq!(l.tables[0].stage, TableStage::Scroll);
    assert!(l.tables[0].frozen.is_some());
    assert_eq!(l.lines.len(), 3);
    assert!(l.lines.iter().any(|x| width(x) > 30));
}

#[test]
fn a_fitting_table_forced_to_scroll_scrolls_too() {
    let l = lay(
        "| a | b |\n|---|---|\n| c | d |",
        80,
        &with(BlockMode::Scroll, "b1"),
    );
    assert_eq!(l.tables[0].stage, TableStage::Scroll);
}

#[test]
fn a_table_forced_to_wrap_takes_shrink_wrap_even_when_the_row_is_tall() {
    let md = format!("| a | b |\n|---|---|\n| x | {} |", "word ".repeat(40));
    let auto = lay(&md, 30, &LayoutOptions::default());
    assert_eq!(auto.tables[0].stage, TableStage::Scroll);
    let l = lay(&md, 30, &with(BlockMode::Wrap, "b1"));
    assert_eq!(l.tables[0].stage, TableStage::ShrinkWrap);
    assert!(l.lines.iter().all(|x| width(x) <= 30));
}

#[test]
fn a_table_forced_to_wrap_stays_scroll_when_the_floors_cannot_fit() {
    let md = "| aaaaaaaa | bbbbbbbb | cccccccc | dddddddd |\n|---|---|---|---|\n| 1 | 2 | 3 | 4 |";
    let l = lay(md, 20, &with(BlockMode::Wrap, "b1"));
    assert_eq!(l.tables[0].stage, TableStage::Scroll);
}

#[test]
fn a_scrolled_code_block_keeps_long_lines_whole_in_a_frame_as_wide_as_them() {
    let l = lay(CODE, 30, &with(BlockMode::Scroll, "b1"));
    let line = "let very_long_line = compute(argument_one, argument_two, argument_three);";
    assert_eq!(l.lines.len(), 3);
    assert_eq!(text(&l.lines[1]), format!("│ {line} │"));
    assert!(l.lines.iter().all(|x| width(x) == line.len() + 4));
}

#[test]
fn a_scrolled_code_block_with_short_lines_keeps_the_full_frame() {
    let a = lay("```\nab\n```", 20, &with(BlockMode::Scroll, "b1"));
    assert_eq!(a, lay("```\nab\n```", 20, &LayoutOptions::default()));
}

#[test]
fn a_wrapped_code_block_is_the_default_layout() {
    let l = lay(CODE, 30, &with(BlockMode::Wrap, "b1"));
    assert_eq!(l, lay(CODE, 30, &LayoutOptions::default()));
    assert!(l.lines.iter().all(|x| width(x) <= 30));
}

#[test]
fn the_mode_applies_to_its_block_only() {
    let md = format!("{TABLE}\n\n{TABLE}");
    let auto = lay(&md, 30, &LayoutOptions::default());
    let l = lay(&md, 30, &with(BlockMode::Scroll, "b2"));
    let of = |l: &Layout, id: &str| -> Vec<String> {
        l.lines.iter().filter(|x| x.block == id).map(text).collect()
    };
    assert_eq!(of(&l, "b1"), of(&auto, "b1"));
    assert_ne!(of(&l, "b2"), of(&auto, "b2"));
}

#[test]
fn incremental_layout_with_a_mode_agrees_with_a_full_layout() {
    let md = format!("{TABLE}\n\n{CODE}");
    let d = doc(&md);
    let o = with(BlockMode::Scroll, "b2");
    let full = layout(&d, 30, &o, Glyphs::Unicode);
    let base = layout(&d, 30, &LayoutOptions::default(), Glyphs::Unicode);
    let part = layout_blocks(
        &d,
        30,
        &o,
        Glyphs::Unicode,
        Some(&base),
        &["b2".to_string()],
    );
    assert_eq!(part, full);
}

proptest! {
    #[test]
    fn a_mode_never_loses_text(
        cells in prop::collection::vec("[a-z]{1,30}( [a-z]{1,12}){0,8}", 1..6),
        // Valid by construction: not starting with a space, and with a
        // letter somewhere. Either the first line starts with a letter,
        // or the code opens with newlines and a later line has one.
        code in prop_oneof![
            "[a-z][a-z ]{0,59}(\n[a-z ]{0,60}){0,3}",
            "\n{1,2}[a-z ]{0,30}[a-z][a-z ]{0,29}(\n[a-z ]{0,60}){0,2}",
        ],
        w in prop::sample::select(vec![0usize, 6, 12, 20, 30, 80]),
        mode in prop::sample::select(vec![BlockMode::Wrap, BlockMode::Scroll]),
    ) {
        let header = vec!["h"; cells.len()].join(" | ");
        let rule = vec!["---"; cells.len()].join("|");
        let md = format!("| {header} |\n|{rule}|\n| {} |\n\n```\n{code}\n```", cells.join(" | "));
        let d = doc(&md);
        let base = layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode);
        let mut o = LayoutOptions::default();
        o.block_modes.insert("b1".to_string(), mode);
        o.block_modes.insert("b2".to_string(), mode);
        let l = layout(&d, w, &o, Glyphs::Unicode);
        prop_assert_eq!(letters(&l), letters(&base), "{:?} at {}", md, w);
        prop_assert_eq!(&l, &layout(&d, w, &o, Glyphs::Unicode));
    }
}
