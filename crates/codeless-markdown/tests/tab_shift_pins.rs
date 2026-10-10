//! Guards: lines after a tab in a list where comrak's columns are right
//! (the tab is consumed exactly by the innermost item, the list is one
//! level, a quote or a second tab intervenes). A fix for the shifted shapes
//! (`tab_shift_spans.rs`) must not move these.

use codeless_markdown::parse;
use codeless_model::{Block, BlockKind, Span, SpanKind};
use codeless_text::TextStore;

fn paragraph(bs: &[Block]) -> Option<&Block> {
    bs.iter()
        .rev()
        .find_map(|b| paragraph(&b.children).or((b.kind == BlockKind::Paragraph).then_some(b)))
}

fn walk(
    spans: &[Span],
    parent: (usize, usize),
    md: &str,
    out: &mut Vec<(SpanKind, usize, String)>,
) {
    let mut prev = parent.0;
    for s in spans {
        let (a, e) = (s.source.start.offset, s.source.end.offset);
        assert!(
            prev <= a && a <= e && e <= parent.1,
            "{md:?}: {s:?} is out of order, overlaps or leaves its parent {parent:?}"
        );
        prev = e;
        out.push((s.kind, a, md[a..e].to_string()));
        if s.kind == SpanKind::Text && s.class.is_none() {
            assert_eq!(&md[a..e], s.text, "{md:?}: a text covers exactly its text");
        }
        walk(&s.children, (a, e), md, out);
    }
}

/// `(kind, start, covered bytes)` of every span of the last paragraph that
/// starts at or after the first tab, in tree order. The structure of the
/// paragraph is checked on the way (order, nesting, leaf texts).
fn tab_line(md: &str) -> Vec<(SpanKind, usize, String)> {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let p = paragraph(&doc.blocks).expect("a paragraph");
    let mut all = Vec::new();
    walk(
        &p.spans,
        (p.source.start.offset, p.source.end.offset),
        md,
        &mut all,
    );
    let tab = md.find('\t').expect("a tab");
    all.into_iter().filter(|s| s.1 >= tab).collect()
}

use SpanKind::{Emphasis, Text};

fn t(kind: SpanKind, start: usize, covers: &str) -> (SpanKind, usize, String) {
    (kind, start, covers.to_string())
}

// "- a\n  - b\n": '\t' 10, 'z' 11.
#[test]
fn a_tab_that_is_exactly_the_inner_items_indent_is_not_shifted() {
    assert_eq!(
        tab_line("- a\n  - b\n\tz *z* z"),
        [
            t(Text, 11, "z "),
            t(Emphasis, 13, "*z*"),
            t(Text, 14, "z"),
            t(Text, 16, " z"),
        ]
    );
}

// Three levels: the tab covers two of them, the line is lazy.
#[test]
fn a_tab_in_three_levels_is_not_shifted() {
    assert_eq!(
        tab_line("- a\n  - b\n    - c\n\tz *z* z"),
        [
            t(Text, 19, "z "),
            t(Emphasis, 21, "*z*"),
            t(Text, 22, "z"),
            t(Text, 24, " z"),
        ]
    );
}

#[test]
fn a_tab_in_one_list_level_is_not_shifted() {
    assert_eq!(
        tab_line("- a\n\tb *c*"),
        [t(Text, 5, "b "), t(Emphasis, 7, "*c*"), t(Text, 8, "c")]
    );
}

#[test]
fn a_tab_after_a_quote_marker_is_not_shifted() {
    // '>' 15, '\t' 16, 'z' 17.
    assert_eq!(
        tab_line("> - a\n>   - é\n>\tz *z* z"),
        [
            t(Text, 17, "z "),
            t(Emphasis, 19, "*z*"),
            t(Text, 20, "z"),
            t(Text, 22, " z"),
        ]
    );
}

#[test]
fn a_lazy_tab_line_below_a_quoted_list_is_not_shifted() {
    // '\t' 15, 'z' 16.
    assert_eq!(
        tab_line("> - a\n>   - é\n\tz *z* z"),
        [
            t(Text, 16, "z "),
            t(Emphasis, 18, "*z*"),
            t(Text, 19, "z"),
            t(Text, 21, " z"),
        ]
    );
}

#[test]
fn two_tabs_are_not_shifted() {
    // '\t' 8, '\t' 9, 'z' 10.
    assert_eq!(
        tab_line(" * * é\n\t\tz *z* z"),
        [
            t(Text, 10, "z "),
            t(Emphasis, 12, "*z*"),
            t(Text, 13, "z"),
            t(Text, 15, " z"),
        ]
    );
}
