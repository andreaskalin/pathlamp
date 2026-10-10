//! A marker with nothing after it is not content of the paragraph or list
//! it follows; the quote that owns the marker still reaches it.

use codeless_markdown::parse;
use codeless_model::{Block, BlockKind};
use codeless_text::TextStore;

fn top(s: &str) -> Vec<Block> {
    parse("t.md", TextStore::from_bytes(s.as_bytes())).blocks
}

fn para(b: &Block) -> &Block {
    match b.kind {
        BlockKind::Paragraph => b,
        _ => para(&b.children[0]),
    }
}

fn ends(s: &str) -> (usize, usize) {
    let bs = top(s);
    let q = &bs[0];
    (q.source.end.offset, para(q).source.end.offset)
}

#[test]
fn a_trailing_marker_with_nothing_after_it_ends_the_paragraph_before_it() {
    assert_eq!(ends("> a\n>"), (5, 3));
    assert_eq!(ends("> a\n> "), (6, 3));
    assert_eq!(ends("> **\n> "), (7, 4));
}

#[test]
fn a_trailing_marker_line_of_a_nested_quote_is_not_content() {
    assert_eq!(ends("> > a\n> "), (8, 5));
}

#[test]
fn a_list_in_a_quote_ends_before_the_quotes_empty_marker_line() {
    let bs = top("> - a\n>");
    let list = &bs[0].children[0];
    assert_eq!(list.source.end.offset, 5);
    assert_eq!(bs[0].source.end.offset, 7);
}
