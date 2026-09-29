//! Incremental layout by top-level block.

mod common;

use codeless_layout::{
    BlockId, Cell, Glyphs, Layout, LayoutOptions, layout, layout_block, layout_blocks,
};
use common::{doc, lay, width};

const INLINES: &str = include_str!("../../../fixtures/markdown/inlines.md");
const BLOCKS: &str = include_str!("../../../fixtures/markdown/blocks.md");

fn top(id: &str) -> &str {
    id.split('.').next().unwrap()
}

/// The lines of `full` that belong to the given top-level blocks, each
/// with its cells' source offsets.
fn lines_of(l: &Layout, blocks: &[BlockId]) -> Vec<(codeless_layout::Line, Vec<Option<usize>>)> {
    l.lines
        .iter()
        .enumerate()
        .filter(|(_, line)| blocks.iter().any(|b| b == top(&line.block)))
        .map(|(i, line)| {
            let map = (0..width(line))
                .map(|col| l.map.to_source(Cell { line: i, col }))
                .collect();
            (line.clone(), map)
        })
        .collect()
}

fn subset(d: &codeless_model::Document) -> Vec<BlockId> {
    d.blocks.iter().step_by(3).map(|b| b.id.clone()).collect()
}

#[test]
fn a_subset_of_blocks_lays_out_like_the_whole_document() {
    for md in [INLINES, BLOCKS] {
        let d = doc(md);
        let blocks = subset(&d);
        assert!(blocks.len() > 1);
        let part = layout_blocks(
            &d,
            80,
            &LayoutOptions::default(),
            Glyphs::Unicode,
            None,
            &blocks,
        );
        let full = lay(&d);
        assert!(part.lines.len() < full.lines.len());
        assert_eq!(lines_of(&part, &blocks), lines_of(&full, &blocks));
        assert_eq!(part.lines.len(), lines_of(&full, &blocks).len());
    }
}

#[test]
fn unchanged_blocks_are_reused_from_the_previous_layout() {
    let d = doc(INLINES);
    let full = lay(&d);
    assert!(!full.lines.is_empty());
    let blocks = subset(&d);
    let again = layout_blocks(
        &d,
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
        Some(&full),
        &blocks,
    );
    assert_eq!(again, full);
}

#[test]
fn a_block_missing_from_the_previous_layout_is_filled_in_later() {
    let d = doc(INLINES);
    let blocks = subset(&d);
    let part = layout_blocks(
        &d,
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
        None,
        &blocks,
    );
    assert!(!part.lines.is_empty());
    let rest: Vec<BlockId> = d
        .blocks
        .iter()
        .map(|b| b.id.clone())
        .filter(|id| !blocks.contains(id))
        .collect();
    let whole = layout_blocks(
        &d,
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
        Some(&part),
        &rest,
    );
    assert_eq!(whole, lay(&d));
}

#[test]
fn one_block_lays_out_like_its_lines_in_the_whole_document() {
    let d = doc(BLOCKS);
    let full = lay(&d);
    for (i, b) in d.blocks.iter().enumerate() {
        let one = layout_block(&d, i, 80, &LayoutOptions::default(), Glyphs::Unicode);
        assert!(!one.lines.is_empty(), "{}", b.id);
        assert_eq!(
            lines_of(&one, std::slice::from_ref(&b.id)),
            lines_of(&full, std::slice::from_ref(&b.id))
        );
    }
}

#[test]
fn layout_is_the_same_as_laying_out_every_block() {
    let d = doc(BLOCKS);
    let all: Vec<BlockId> = d.blocks.iter().map(|b| b.id.clone()).collect();
    assert!(!lay(&d).lines.is_empty());
    assert_eq!(
        layout_blocks(
            &d,
            80,
            &LayoutOptions::default(),
            Glyphs::Unicode,
            None,
            &all
        ),
        layout(&d, 80, &LayoutOptions::default(), Glyphs::Unicode)
    );
}
