//! Block kinds without their own layout yet keep all their text.

mod common;

use common::{doc, lay, texts};

#[test]
fn a_heading_lays_out_its_spans() {
    let l = lay(&doc("# A *b*"));
    assert_eq!(texts(&l), vec!["A b"]);
    assert_eq!(l.lines[0].block, "b1");
}

#[test]
fn a_code_block_lays_out_its_source_lines() {
    let md = "```rust\nfn x() {\n\n}\n```";
    let l = lay(&doc(md));
    assert_eq!(texts(&l), vec!["```rust", "fn x() {", "", "}", "```"]);
    assert!(
        l.lines
            .iter()
            .flat_map(|l| &l.runs)
            .all(|r| r.class == "code.block")
    );
    let src: Vec<_> = l
        .lines
        .iter()
        .map(|line| &md[line.source.start.offset..line.source.end.offset])
        .collect();
    assert_eq!(src, vec!["```rust", "fn x() {", "", "}", "```"]);
}

#[test]
fn source_lines_are_sanitised() {
    let l = lay(&doc("```\na\x1bb\tc\n```"));
    assert_eq!(texts(&l)[1], "a^[b    c");
}

#[test]
fn container_children_are_laid_out_with_their_own_ids() {
    let l = lay(&doc(
        "> quoted *text*\n>\n> > inner one\n> >\n> > inner two",
    ));
    assert_eq!(texts(&l), vec!["quoted text", "inner one", "inner two"]);
    let ids: Vec<_> = l.lines.iter().map(|l| l.block.as_str()).collect();
    assert_eq!(ids, vec!["b1.1", "b1.2.1", "b1.2.2"]);
}

#[test]
fn table_cells_keep_their_text() {
    let l = lay(&doc("| a | b |\n|---|---|\n| c | `d` |"));
    assert_eq!(texts(&l), vec!["a", "b", "c", "d"]);
    assert!(l.lines.iter().all(|l| l.block == "b1"));
}

#[test]
fn html_and_rules_lay_out_their_source_lines() {
    let l = lay(&doc("<div>\nx\n</div>\n\n---"));
    assert_eq!(texts(&l), vec!["<div>", "x", "</div>", "---"]);
    assert_eq!(l.lines[0].runs[0].class, "html.block");
    assert_eq!(l.lines[3].runs[0].class, "text");
}

#[test]
fn every_fixture_lays_out_without_losing_or_leaking_characters() {
    for md in [
        include_str!("../../../fixtures/markdown/blocks.md"),
        include_str!("../../../fixtures/markdown/gfm.md"),
        include_str!("../../../fixtures/markdown/links.md"),
        include_str!("../../../fixtures/markdown/nested-lists.md"),
        include_str!("../../../fixtures/markdown/idea-review.md"),
        include_str!("../../../fixtures/hostile/deep-nesting.md"),
    ] {
        let l = lay(&doc(md));
        assert!(!l.lines.is_empty());
        for line in &l.lines {
            for r in &line.runs {
                assert!(!r.text.chars().any(char::is_control), "{:?}", r.text);
            }
        }
    }
}
