//! Where the shift of a tab-indented continuation line is read from: the
//! first inline node after the line's break starts at the first byte after
//! the line's indent, whatever it is (an escape, an entity, inline HTML,
//! markup), and a node that spans lines takes each end's own line's shift.
//! Lines whose columns are right, with or without a tab, do not move.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Span, SpanKind};
use pathlamp_text::TextStore;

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
        walk(&s.children, (a, e), md, out);
    }
}

/// `(kind, start, covered bytes)` of every span of the last paragraph, in
/// tree order.
fn spans(md: &str) -> Vec<(SpanKind, usize, String)> {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let p = paragraph(&doc.blocks).expect("a paragraph");
    let mut all = Vec::new();
    walk(
        &p.spans,
        (p.source.start.offset, p.source.end.offset),
        md,
        &mut all,
    );
    all
}

use SpanKind::{Break, Code, Emphasis, Text};

fn t(kind: SpanKind, start: usize, covers: &str) -> (SpanKind, usize, String) {
    (kind, start, covers.to_string())
}

// '\t' 8, '\\' 9, '*' 10, 'z' 11, ' ' 12, '*z*' 13..16, ' ' 16, 'z' 17.
// comrak starts an escaped character's text after its backslash, on top of
// the line's shift.
#[test]
fn an_escape_at_the_start_of_a_shifted_line() {
    assert_eq!(
        spans(" * * é\n\t\\*z *z* z")[2..],
        [
            t(Text, 9, "\\*z "),
            t(Emphasis, 13, "*z*"),
            t(Text, 14, "z"),
            t(Text, 16, " z"),
        ]
    );
}

// "- é\n" 0..5, "  1. b\n" 5..12, '\t' 12, '\\' 13, '*' 14, 'z' 15, ' ' 16,
// '*z*' 17..20, ' ' 20, 'z' 21.
#[test]
fn an_escape_at_the_start_of_a_line_shifted_by_two() {
    assert_eq!(
        spans("- é\n  1. b\n\t\\*z *z* z")[2..],
        [
            t(Text, 13, "\\*z "),
            t(Emphasis, 17, "*z*"),
            t(Text, 18, "z"),
            t(Text, 20, " z"),
        ]
    );
}

// '\t' 4, '\\' 5, '*' 6, 'b' 7, ' ' 8, '*c*' 9..12, ' ' 12, 'd' 13. The
// text starts a byte after the indent because of the backslash: no shift.
#[test]
fn an_escape_at_the_start_of_an_unshifted_tab_line_is_no_shift() {
    assert_eq!(
        spans("- a\n\t\\*b *c* d")[2..],
        [
            t(Text, 5, "\\*b "),
            t(Emphasis, 9, "*c*"),
            t(Text, 10, "c"),
            t(Text, 12, " d"),
        ]
    );
}

// '&amp;' 9..14, ' ' 14, '*z*' 15..18, ' ' 18, 'z' 19.
#[test]
fn an_entity_at_the_start_of_a_shifted_line() {
    assert_eq!(
        spans(" * * é\n\t&amp; *z* z")[2..],
        [
            t(Text, 9, "&amp; "),
            t(Emphasis, 15, "*z*"),
            t(Text, 16, "z"),
            t(Text, 18, " z"),
        ]
    );
}

// '<b>' 9..12, 'z' 12, '</b>' 13..17, ' ' 17, '*z*' 18..21.
#[test]
fn inline_html_at_the_start_of_a_shifted_line() {
    assert_eq!(
        spans(" * * é\n\t<b>z</b> *z*")[2..],
        [
            t(Text, 9, "<b>"),
            t(Text, 12, "z"),
            t(Text, 13, "</b>"),
            t(Text, 17, " "),
            t(Emphasis, 18, "*z*"),
            t(Text, 19, "z"),
        ]
    );
}

// 'z' 9, ' ' 10, '*' 11, 'a' 12, '\n' 13, '\t' 14, 'b' 15, '*' 16, ' ' 17,
// 'c' 18.
#[test]
fn emphasis_over_a_break_between_two_shifted_lines() {
    assert_eq!(
        spans(" * * é\n\tz *a\n\tb* c")[2..],
        [
            t(Text, 9, "z "),
            t(Emphasis, 11, "*a\n\tb*"),
            t(Text, 12, "a"),
            t(Break, 13, "\n"),
            t(Text, 15, "b"),
            t(Text, 17, " c"),
        ]
    );
}

// 'é' 5..7, ' ' 7, '*' 8, 'a' 9, '\n' 10, '\t' 11, 'b' 12, '*' 13, ' ' 14,
// 'c' 15. The start is on a line that is right, the end on a shifted one.
#[test]
fn emphasis_from_an_unshifted_line_onto_a_shifted_one() {
    assert_eq!(
        spans(" * * é *a\n\tb* c"),
        [
            t(Text, 5, "é "),
            t(Emphasis, 8, "*a\n\tb*"),
            t(Text, 9, "a"),
            t(Break, 10, "\n"),
            t(Text, 12, "b"),
            t(Text, 14, " c"),
        ]
    );
}

// '`' 9, 'a' 10, '\n' 11, '\t' 12, 'b' 13, '`' 14, ' ' 15, 'c' 16.
#[test]
fn a_code_span_over_two_shifted_lines_and_the_text_after_it() {
    assert_eq!(
        spans(" * * é\n\t`a\n\tb` c")[2..],
        [t(Code, 9, "`a\n\tb`"), t(Text, 15, " c")]
    );
}

// No tab: the first node of the second line starts after the quote marker,
// two bytes into the line, and that is not a shift.
#[test]
fn a_quoted_continuation_line_without_a_tab_is_never_shifted() {
    assert_eq!(
        spans("> a\n> b *c* d"),
        [
            t(Text, 2, "a"),
            t(Break, 3, "\n"),
            t(Text, 6, "b "),
            t(Emphasis, 8, "*c*"),
            t(Text, 9, "c"),
            t(Text, 11, " d"),
        ]
    );
}
