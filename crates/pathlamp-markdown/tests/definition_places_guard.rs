//! What is right today beside `definition_places.rs` and stays so
//! (release 2, places-after-definition): the block's own range, and the
//! paragraphs whose first line comrak does not take as a definition.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Span};
use pathlamp_text::TextStore;

/// The source of the last block that is not a container.
fn last_leaf<'a>(md: &'a str, blocks: &[Block]) -> Option<&'a str> {
    let block = blocks.last()?;
    last_leaf(md, &block.children).or(Some(
        &md[block.source.start.offset..block.source.end.offset],
    ))
}

fn block_source(md: &str) -> String {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    last_leaf(md, &doc.blocks).expect("a block").to_string()
}

/// The source of every span, depth first, of the first block of `md`.
fn sources(md: &str) -> Vec<String> {
    fn walk(spans: &[Span], md: &str, out: &mut Vec<String>) {
        for s in spans {
            out.push(md[s.source.start.offset..s.source.end.offset].to_string());
            walk(&s.children, md, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut block = &doc.blocks[0];
    while let Some(child) = block.children.first() {
        block = child;
    }
    let mut out = Vec::new();
    walk(&block.spans, md, &mut out);
    out
}

/// The definitions' lines are part of the block's source: no block of
/// their own holds them.
#[test]
fn the_block_of_the_text_starts_at_the_definitions() {
    assert_eq!(block_source("[z]: /z\nb *c*\n"), "[z]: /z\nb *c*");
    assert_eq!(block_source("> [z]: /z\n> b\n"), "[z]: /z\n> b");
    assert_eq!(block_source("- [z]: /z\n  b\n"), "[z]: /z\n  b");
    assert_eq!(block_source("[z]: /z\nb\n===\n"), "[z]: /z\nb\n===");
    assert_eq!(block_source("# h\n[z]: /z\nb\n"), "[z]: /z\nb");
}

#[test]
fn a_first_line_that_is_no_definition_is_text() {
    assert_eq!(
        sources("[z]: /z x\nb *c*\n"),
        ["[z]: /z x", "\n", "b ", "*c*", "c"]
    );
}

#[test]
fn a_definition_above_a_table_is_text_and_has_its_source() {
    assert_eq!(
        sources("[z]: /z\nb *c*\n| h |\n|---|\n"),
        ["[z]: /z", "\n", "b ", "*c*", "c"]
    );
}

#[test]
fn a_definition_after_a_task_marker_is_text() {
    assert_eq!(
        sources("- [x] [z]: /z\n  b *c*\n"),
        ["[z]: /z", "\n", "b ", "*c*", "c"]
    );
}
