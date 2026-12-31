//! Places on a tab-indented line that no inline node starts: one that a
//! code span or an HTML tag runs onto, or that closes a link, under each
//! kind of block whose indent can split the tab, which shifted the columns
//! of comrak 0.55 (release 2, inline-places-parser).

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, SpanKind};
use pathlamp_text::TextStore;

fn paragraphs<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
    for block in blocks {
        if block.kind == BlockKind::Paragraph {
            out.push(block);
        }
        paragraphs(&block.children, out);
    }
}

/// The source of the emphasis of `md` and of the text after it.
fn emphasis_and_text(md: &str) -> (String, String) {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut all = Vec::new();
    paragraphs(&doc.blocks, &mut all);
    let (spans, i) = all
        .iter()
        .find_map(|p| {
            let i = p.spans.iter().position(|s| s.kind == SpanKind::Emphasis)?;
            Some((&p.spans, i))
        })
        .expect("an emphasis");
    let source = |i: usize| {
        let range = spans[i].source;
        md[range.start.offset..range.end.offset].to_string()
    };
    (source(i), source(i + 1))
}

fn check(md: &str) {
    let expected = ("*b*".to_string(), " c".to_string());
    assert_eq!(emphasis_and_text(md), expected, "{md:?}");
}

#[test]
fn emphasis_after_a_code_span_that_runs_onto_a_shifted_line() {
    check("1. - x `a\n\t`*b* c");
}

#[test]
fn emphasis_after_an_html_tag_that_runs_onto_a_shifted_line() {
    check("1. - x <i\n\tn='1'>*b* c");
}

// Each of these lines closes a link and stops in the middle of its tab:
// after the item's three columns, a task item's three, a footnote's four and
// an item's two, and an item's two before a quote without its marker.
#[test]
fn emphasis_after_a_closed_link_in_each_kind_of_block() {
    check("1. - [a\n\t](u)*b* c");
    check(" - [ ] a\n   - [a\n\t](u)*b* c");
    check("1. [x] a\n   - [a\n\t](u)*b* c");
    check("-\t[ ] a\n\n    - [a\n\t  \t](u)*b* c");
    check("[^1]: - - [a\n\t\t](u)*b* c\n\nx[^1]\n");
    check("- > [a\n\t](u)*b* c");
}

// The marker takes the rest of the tab.
#[test]
fn emphasis_after_a_quote_marker_that_follows_a_tab() {
    check("- > a\n\t> *b* c");
    check("- > a\n\t>*b* c");
}

// Six columns into the item: no marker, but text of the quote's paragraph.
#[test]
fn emphasis_after_an_angle_bracket_that_is_text() {
    check("- > a\n\t\t> *b* c");
}

// A NUL is no blank to comrak, also in the indent of a line.
#[test]
fn emphasis_after_a_nul_in_the_indent_of_a_line() {
    check("- - - a\n\t\0*b* c");
    check("[^1]: - a\n\t\0*b* c\n\nx[^1]\n");
}
