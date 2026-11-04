//! Block kinds without their own layout yet keep all their text.

mod common;

use common::{doc, lay, texts};

#[test]
fn container_children_are_laid_out_with_their_own_ids() {
    // A footnote has no layout of its own yet; its children keep their ids.
    let l = lay(&doc("text[^1]\n\n[^1]: one\n\n    two"));
    let ids: Vec<_> = l.lines.iter().map(|l| l.block.as_str()).collect();
    assert!(ids.iter().any(|id| id.starts_with("b2.")), "{ids:?}");
}

#[test]
fn quote_children_are_laid_out_with_their_own_ids_under_bars() {
    let l = lay(&doc(
        "> quoted *text*\n>\n> > inner one\n> >\n> > inner two",
    ));
    assert_eq!(
        texts(&l),
        vec![
            "│ quoted text",
            "│ ",
            "│ │ inner one",
            "│ │ ",
            "│ │ inner two"
        ]
    );
    let ids: Vec<_> = l.lines.iter().map(|l| l.block.as_str()).collect();
    assert_eq!(ids, vec!["b1.1", "b1.2", "b1.2.1", "b1.2.2", "b1.2.2"]);
}

#[test]
fn html_lays_out_its_source_lines() {
    let l = lay(&doc("<div>\nx\n</div>"));
    assert_eq!(texts(&l), vec!["<div>", "x", "</div>"]);
    assert_eq!(l.lines[0].runs[0].class, "html.block");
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

#[test]
fn a_line_block_of_token_spans_lays_out_as_the_line_without_spans() {
    use codeless_layout::{Glyphs, LayoutOptions, layout};
    use codeless_model::{Document, Span, SpanKind};
    use codeless_text::TextStore;

    let text = "    indented  line   with   gaps and more than ten columns\n\nx\n";
    let plain = Document::from_text("a.rs", TextStore::from_bytes(text.as_bytes()));
    let mut tokens = plain.clone();
    for (i, block) in tokens.blocks.iter_mut().enumerate() {
        let line = plain.text.line_text(i + 1).unwrap();
        if !line.is_empty() {
            block
                .spans
                .push(Span::new(SpanKind::Token, block.source, line));
        }
    }
    let chopped = LayoutOptions {
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    let at = |d: &Document| layout(d, 10, &chopped, Glyphs::Unicode);
    let (plain, tokens) = (at(&plain), at(&tokens));
    assert_eq!(texts(&tokens), texts(&plain));
    assert_eq!(
        texts(&tokens)[0],
        "    indented  line   with   gaps and more than ten columns"
    );
}
