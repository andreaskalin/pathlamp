//! An HTML tag written over several lines has its own source, from its
//! `<` to its `>`, whatever the prefixes of those lines (release 2,
//! places-above-crlf-table). comrak 0.55 took the end column's prefix
//! from another line of the paragraph when the tag does not start on the
//! paragraph's first line.

mod common;

use common::verify_ranges;
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span};
use pathlamp_text::TextStore;

const ENDINGS: [&str; 3] = ["\n", "\r\n", "\r"];

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

/// The first paragraph or heading with an HTML tag.
fn tagged(blocks: &[Block]) -> Option<&Block> {
    fn has_tag(spans: &[Span]) -> bool {
        spans
            .iter()
            .any(|s| s.class.as_deref() == Some("html.inline") || has_tag(&s.children))
    }
    blocks.iter().find_map(|b| {
        let own = matches!(b.kind, BlockKind::Paragraph | BlockKind::Heading { .. });
        (own && has_tag(&b.spans))
            .then_some(b)
            .or_else(|| tagged(&b.children))
    })
}

/// With every line ending, the spans of the paragraph with a tag in `md`
/// have the sources `expected`, both written with `\n`.
fn check(md: &str, expected: &[&str]) {
    fn walk<'m>(md: &'m str, spans: &[Span], out: &mut Vec<&'m str>) {
        for s in spans {
            out.push(&md[s.source.start.offset..s.source.end.offset]);
            walk(md, &s.children, out);
        }
    }
    for end in ENDINGS {
        let md = md.replace('\n', end);
        let doc = parse_str(&md);
        let block = tagged(&doc.blocks).expect("a tag");
        let mut found = Vec::new();
        walk(&md, &block.spans, &mut found);
        let expected: Vec<_> = expected.iter().map(|s| s.replace('\n', end)).collect();
        assert_eq!(found, expected, "{md:?}");
        // The block keeps the lines of definitions; its spans start later.
        let start = block.spans[0].source.start.offset;
        let within = (start, block.source.end.offset);
        assert_eq!(verify_ranges(&doc, &block.spans, within), Ok(()), "{md:?}");
    }
}

#[test]
fn a_tag_under_a_line_in_a_quote() {
    check(
        "> x\n> <a\nb> *c*\n",
        &["x", "\n", "<a\nb>", " ", "*c*", "c"],
    );
    check(
        "> x\ny <a\n> b> *c*\n",
        &["x", "\n", "y ", "<a\n> b>", " ", "*c*", "c"],
    );
}

#[test]
fn a_tag_under_a_line_in_a_list() {
    check(
        "- y\n  z <a\nb> *c*\n",
        &["y", "\n", "z ", "<a\nb>", " ", "*c*", "c"],
    );
    check(
        "- y\nz <a\n  b> *c*\n",
        &["y", "\n", "z ", "<a\n  b>", " ", "*c*", "c"],
    );
    check(
        "1. - y\n\t <a\nb> *c*\n",
        &["y", "\n", "<a\nb>", " ", "*c*", "c"],
    );
}

#[test]
fn a_tag_under_an_indented_line_outside_any_block() {
    check(
        "x\ny <a\n   b> *c*\n",
        &["x", "\n", "y ", "<a\n   b>", " ", "*c*", "c"],
    );
}

#[test]
fn a_tag_of_three_lines_and_two_tags() {
    check(
        "> x\n> <a\n> b\nc> *d*\n",
        &["x", "\n", "<a\n> b\nc>", " ", "*d*", "d"],
    );
    check(
        "> <a\n> b> *d*\n> <e\nf> *g*\n",
        &["<a\n> b>", " ", "*d*", "d", "\n", "<e\nf>", " ", "*g*", "g"],
    );
}

#[test]
fn a_tag_inside_emphasis_in_a_setext_heading() {
    check(
        "> x\n> *<a\nb>* c\n> ===\n",
        &["x", "\n", "*<a\nb>*", "<a\nb>", " c"],
    );
}

#[test]
fn a_tag_in_a_footnote() {
    let md = "[^1]: x\n    <a\nb> *c*\n\ny[^1]\n";
    check(md, &["x", "\n", "<a\nb>", " ", "*c*", "c"]);
}

#[test]
fn a_tag_after_a_definition() {
    check(
        "> [z]: /z\n> x\n> <a\nb> *c*\n",
        &["x", "\n", "<a\nb>", " ", "*c*", "c"],
    );
}

#[test]
fn a_tag_in_a_paragraph_above_a_table() {
    check(
        "> x\n> <a\nb> *c*\n> | a |\n> |---|\n",
        &["x", "\n", "<a\nb>", " ", "*c*", "c"],
    );
}

/// A tag on the paragraph's first line is right already.
#[test]
fn a_tag_on_the_first_line() {
    check("> <a\nb> *c*\n", &["<a\nb>", " ", "*c*", "c"]);
    check("> <a\n> b> *c*\n", &["<a\n> b>", " ", "*c*", "c"]);
}
