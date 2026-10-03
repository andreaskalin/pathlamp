//! Headings, rules and the spacing between blocks.

mod common;

use codeless_layout::{Cell, Glyphs, LayoutOptions, layout, spacing};
use common::{doc, lay, text, texts};

const BLOCKS: &str = include_str!("../../../fixtures/markdown/blocks.md");
const IDEA_REVIEW: &str = include_str!("../../../fixtures/markdown/idea-review.md");

fn lay_at(md: &str, width: usize, glyphs: Glyphs) -> codeless_layout::Layout {
    layout(&doc(md), width, &LayoutOptions::default(), glyphs)
}

fn plain(md: &str, width: usize) -> String {
    texts(&lay_at(md, width, Glyphs::Unicode)).join("\n")
}

#[test]
fn a_level_2_heading_keeps_its_prefix_and_has_class_heading_2() {
    let l = lay(&doc("para\n\n## Title here\n"));
    let line = l.lines.iter().rfind(|l| l.block == "b2").unwrap();
    assert_eq!(text(line), "## Title here");
    assert_eq!(line.runs[0].text, "## ");
    assert_eq!(line.runs[0].class, "heading.2.prefix");
    assert_eq!(line.runs[1].text, "Title here");
    assert_eq!(line.runs[1].class, "heading.2");
}

#[test]
fn every_level_has_its_own_class_and_prefix() {
    for n in 1..=6usize {
        let l = lay(&doc(&format!("{} T\n", "#".repeat(n))));
        assert_eq!(text(&l.lines[0]), format!("{} T", "#".repeat(n)));
        assert_eq!(l.lines[0].runs[0].class, format!("heading.{n}.prefix"));
        assert_eq!(l.lines[0].runs[1].class, format!("heading.{n}"));
    }
}

#[test]
fn inline_markup_in_a_heading_nests_the_class() {
    let l = lay(&doc("## a **b** `c`\n"));
    let classes: Vec<(&str, &str)> = l.lines[0]
        .runs
        .iter()
        .map(|r| (r.text.as_str(), r.class.as_str()))
        .collect();
    assert_eq!(
        classes,
        vec![
            ("## ", "heading.2.prefix"),
            ("a ", "heading.2"),
            ("b", "heading.2.strong"),
            (" ", "heading.2"),
            ("c", "heading.2.code.inline"),
        ]
    );
}

#[test]
fn a_setext_heading_gets_the_same_prefix() {
    let l = lay(&doc("Title\n=====\n"));
    assert_eq!(texts(&l), vec!["# Title"]);
}

#[test]
fn a_wrapped_heading_hangs_under_its_text() {
    let l = lay_at("## aaa bbb ccc\n", 9, Glyphs::Unicode);
    assert_eq!(texts(&l), vec!["## aaa", "   bbb", "   ccc"]);
    assert_eq!(l.lines[1].runs[0].class, "prefix");
    assert_eq!(l.lines[1].runs[1].class, "heading.2");
}

#[test]
fn the_heading_prefix_maps_to_no_source_and_the_text_to_its_source() {
    let l = lay(&doc("## Hi\n"));
    for col in 0..3 {
        assert_eq!(l.map.to_source(Cell { line: 0, col }), None);
    }
    assert_eq!(l.map.to_source(Cell { line: 0, col: 3 }), Some(3));
    assert_eq!(l.map.to_cell(3), Some(Cell { line: 0, col: 3 }));
}

#[test]
fn two_blank_lines_above_a_heading_and_one_below() {
    let l = lay(&doc("first\n\n## H\n\nafter\n"));
    assert_eq!(texts(&l), vec!["first", "", "", "## H", "", "after"]);
}

#[test]
fn a_first_heading_has_no_blank_lines_above() {
    let l = lay(&doc("# H\n\ntext\n"));
    assert_eq!(texts(&l), vec!["# H", "", "text"]);
}

#[test]
fn a_heading_after_a_heading_has_two_blank_lines_between() {
    let l = lay(&doc("# A\n\n## B\n"));
    assert_eq!(texts(&l), vec!["# A", "", "", "## B"]);
}

#[test]
fn other_blocks_have_one_blank_line_between_and_none_at_the_edges() {
    let l = lay(&doc("one\n\ntwo\n\nthree\n"));
    assert_eq!(texts(&l), vec!["one", "", "two", "", "three"]);
}

#[test]
fn blank_lines_have_no_runs_no_cells_and_belong_to_the_block_they_precede() {
    let d = doc("first\n\n## H\n");
    let l = lay(&d);
    let blanks: Vec<usize> = (0..l.lines.len())
        .filter(|&i| l.lines[i].runs.is_empty())
        .collect();
    assert_eq!(blanks, vec![1, 2]);
    for &i in &blanks {
        assert_eq!(l.lines[i].block, "b2");
        assert_eq!(l.map.to_source(Cell { line: i, col: 0 }), None);
        let s = l.lines[i].source;
        assert_eq!(s.start, s.end);
    }
    // The first stands for the blank source line, the second for the
    // heading: there is no second blank line in the source.
    assert_eq!(l.lines[1].source.start.offset, "first\n".len());
    assert_eq!(
        l.lines[2].source.start.offset,
        d.blocks[1].source.start.offset
    );
}

#[test]
fn an_empty_document_has_no_lines() {
    assert!(lay(&doc("")).lines.is_empty());
}

#[test]
fn the_spacing_rule_is_exposed() {
    assert_eq!(spacing::blank_lines_above(&doc("# a").blocks[0].kind, 0), 0);
    assert_eq!(spacing::blank_lines_above(&doc("# a").blocks[0].kind, 3), 2);
    assert_eq!(spacing::blank_lines_above(&doc("a").blocks[0].kind, 3), 1);
    assert_eq!(spacing::nested_blank_lines(), 1);
}

#[test]
fn a_rule_is_five_dashes_of_class_rule_under_unicode_and_basic() {
    for g in [Glyphs::Unicode, Glyphs::Basic] {
        let l = lay_at("a\n\n***\n\nb\n", 80, g);
        assert_eq!(texts(&l), vec!["a", "", "─────", "", "b"]);
        assert_eq!(l.lines[2].runs.len(), 1);
        assert_eq!(l.lines[2].runs[0].class, "rule");
    }
}

#[test]
fn a_rule_is_five_hyphens_under_ascii() {
    let l = lay_at("a\n\n---\n\nb\n", 80, Glyphs::Ascii);
    assert_eq!(texts(&l), vec!["a", "", "-----", "", "b"]);
}

#[test]
fn a_rule_is_never_wider_than_the_width() {
    let l = lay_at("* * *\n", 3, Glyphs::Unicode);
    assert_eq!(texts(&l), vec!["───"]);
    assert_eq!(texts(&lay_at("* * *\n", 0, Glyphs::Unicode)), vec![""]);
}

#[test]
fn a_rule_maps_to_its_source() {
    let l = lay_at("* * *\n", 80, Glyphs::Unicode);
    for col in 0..5 {
        assert_eq!(l.map.to_source(Cell { line: 0, col }), Some(0));
    }
    assert_eq!(l.map.to_cell(2), Some(Cell { line: 0, col: 0 }));
}

#[test]
fn the_blocks_fixture_reads_as_markless_lays_it_out() {
    let s = plain(BLOCKS, 80);
    assert!(s.starts_with("# ATX heading\n\n\n# Setext heading\n\nA paragraph"));
    assert!(s.contains("\n\n─────\n\n"));
}

#[test]
fn in_the_idea_review_fixture_headings_have_two_blank_lines_above() {
    let s = plain(IDEA_REVIEW, 80);
    let first: Vec<&str> = s.lines().take(30).collect();
    headings_have_two_blank_lines_above(&first);
}

fn headings_have_two_blank_lines_above(first: &[&str]) {
    assert!(first[0].starts_with("# "), "{first:?}");
    for (i, l) in first.iter().enumerate().skip(1) {
        if l.starts_with("## ") {
            assert!(first[i - 1].is_empty() && first[i - 2].is_empty(), "{l}");
            assert!(!first[i - 3].is_empty(), "{l}");
        }
    }
}

#[test]
fn incremental_layout_keeps_the_blank_lines_of_a_block() {
    let d = doc("# A\n\ntext\n\n## B\n\n---\n\nend\n");
    let full = lay(&d);
    for (i, b) in d.blocks.iter().enumerate() {
        let one =
            codeless_layout::layout_block(&d, i, 80, &LayoutOptions::default(), Glyphs::Unicode);
        let mine: Vec<_> = full
            .lines
            .iter()
            .filter(|l| l.block == b.id)
            .cloned()
            .collect();
        assert_eq!(one.lines, mine, "{}", b.id);
    }
    let all: Vec<_> = d.blocks.iter().map(|b| b.id.clone()).collect();
    let again = codeless_layout::layout_blocks(
        &d,
        80,
        &LayoutOptions::default(),
        Glyphs::Unicode,
        Some(&full),
        &all[1..2],
    );
    assert_eq!(again, full);
}

#[test]
fn a_heading_in_a_list_keeps_the_class_of_the_marker() {
    let l = lay(&doc("- # T\n"));
    let classes: Vec<&str> = l.lines[0].runs.iter().map(|r| r.class.as_str()).collect();
    assert_eq!(
        classes,
        vec!["list.marker", "heading.1.prefix", "heading.1"]
    );
}
