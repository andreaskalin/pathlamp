//! Spans that are not plain text, and the texts after them, on a line that
//! starts with a tab that is a nested list item's indent.
//!
//! comrak 0.55 had every column on such a line (start and end, of every node)
//! shifted by the columns of the tab left over after the outer item's
//! content column. Each test states the byte ranges that are true and the
//! bytes they cover. The model's rule: emphasis, strong, strike, code, link
//! and image cover their delimiters (the whole `*z*`, `**s**`, `~~d~~`,
//! `` `c` ``, `[l](u)`, `![i](u)`, `<url>`); a leaf text covers exactly its
//! text; siblings are in order and do not overlap; a child lies in its
//! parent.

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

use SpanKind::{Code, Emphasis, Image, Link, Strike, Strong, Text};

fn t(kind: SpanKind, start: usize, covers: &str) -> (SpanKind, usize, String) {
    (kind, start, covers.to_string())
}

// Bytes of " * * é\n\tz *z* z": ' ' 0, '*' 1, ' ' 2, '*' 3, ' ' 4, 'é' 5..7,
// '\n' 7, '\t' 8, 'z' 9, ' ' 10, '*' 11, 'z' 12, '*' 13, ' ' 14, 'z' 15.
#[test]
fn story_example_one_emphasis_and_the_text_after_it() {
    assert_eq!(
        tab_line(" * * é\n\tz *z* z"),
        [
            t(Text, 9, "z "),
            t(Emphasis, 11, "*z*"),
            t(Text, 12, "z"),
            t(Text, 14, " z"),
        ]
    );
}

// '\t' 8, 'z' 9, '*' 10, 'z' 11, '*' 12, 'z' 13, '*' 14.
#[test]
fn story_example_two_emphasis_and_a_last_text_with_a_star() {
    assert_eq!(
        tab_line(" * * é\n\tz*z*z*"),
        [
            t(Text, 9, "z"),
            t(Emphasis, 10, "*z*"),
            t(Text, 11, "z"),
            t(Text, 13, "z*"),
        ]
    );
}

// '\t' 8, 'z' 9, ' ' 10, '[' 11, 'l' 12, ']' 13, '(' 14, 'u' 15, ')' 16.
#[test]
fn a_link_after_the_tab_covers_its_whole_syntax() {
    assert_eq!(
        tab_line(" * * é\n\tz [l](u) z"),
        [
            t(Text, 9, "z "),
            t(Link, 11, "[l](u)"),
            t(Text, 12, "l"),
            t(Text, 17, " z"),
        ]
    );
}

// '`' 11, 'c' 12, '`' 13.
#[test]
fn inline_code_after_the_tab_covers_its_backticks() {
    assert_eq!(
        tab_line(" * * é\n\tz `c` z"),
        [t(Text, 9, "z "), t(Code, 11, "`c`"), t(Text, 14, " z")]
    );
}

// '**' 11..13, 's' 13, '**' 14..16.
#[test]
fn strong_emphasis_after_the_tab_covers_its_delimiters() {
    assert_eq!(
        tab_line(" * * é\n\tz **s** z"),
        [
            t(Text, 9, "z "),
            t(Strong, 11, "**s**"),
            t(Text, 13, "s"),
            t(Text, 16, " z"),
        ]
    );
}

#[test]
fn strikethrough_after_the_tab_covers_its_delimiters() {
    assert_eq!(
        tab_line(" * * é\n\tz ~~d~~ z"),
        [
            t(Text, 9, "z "),
            t(Strike, 11, "~~d~~"),
            t(Text, 13, "d"),
            t(Text, 16, " z"),
        ]
    );
}

// '<' 11, "http://a.b" 12..22, '>' 22.
#[test]
fn an_autolink_after_the_tab_covers_its_angle_brackets() {
    assert_eq!(
        tab_line(" * * é\n\tz <http://a.b> z"),
        [
            t(Text, 9, "z "),
            t(Link, 11, "<http://a.b>"),
            t(Text, 12, "http://a.b"),
            t(Text, 23, " z"),
        ]
    );
}

// '!' 11, '[' 12, 'i' 13, ']' 14, '(' 15, 'u' 16, ')' 17.
#[test]
fn an_image_after_the_tab_covers_its_whole_syntax() {
    assert_eq!(
        tab_line(" * * é\n\tz ![i](u) z"),
        [
            t(Text, 9, "z "),
            t(Image, 11, "![i](u)"),
            t(Text, 13, "i"),
            t(Text, 18, " z")
        ]
    );
}

// No text before the markup to anchor on: '*' 9.
#[test]
fn emphasis_at_the_very_start_of_the_tab_line() {
    assert_eq!(
        tab_line(" * * é\n\t*z* z"),
        [t(Emphasis, 9, "*z*"), t(Text, 10, "z"), t(Text, 12, " z")]
    );
}

#[test]
fn a_link_at_the_very_start_of_the_tab_line() {
    assert_eq!(
        tab_line(" * * é\n\t[l](u) z"),
        [t(Link, 9, "[l](u)"), t(Text, 10, "l"), t(Text, 15, " z")]
    );
}

// '*' 9, 'a' 10, '*' 11, ' ' 12, '*' 13, 'b' 14, '*' 15, ' ' 16, 'z' 17.
#[test]
fn two_emphases_on_the_line_each_hold_their_own_bytes() {
    assert_eq!(
        tab_line(" * * é\n\t*a* *b* z"),
        [
            t(Emphasis, 9, "*a*"),
            t(Text, 10, "a"),
            t(Text, 12, " "),
            t(Emphasis, 13, "*b*"),
            t(Text, 14, "b"),
            t(Text, 16, " z"),
        ]
    );
}

#[test]
fn text_markup_text_markup_text_on_one_line() {
    // 'z' 9, ' ' 10, '*a*' 11..14, ' z ' 14..17, '*b*' 17..20, ' z' 20.
    assert_eq!(
        tab_line(" * * é\n\tz *a* z *b* z"),
        [
            t(Text, 9, "z "),
            t(Emphasis, 11, "*a*"),
            t(Text, 12, "a"),
            t(Text, 14, " z "),
            t(Emphasis, 17, "*b*"),
            t(Text, 18, "b"),
            t(Text, 20, " z"),
        ]
    );
}

// The first line ends with an emoji: 'é' 5..7, '😀' 7..11, '\n' 11, '\t' 12.
#[test]
fn an_emoji_before_the_tab_does_not_change_the_columns_after_it() {
    assert_eq!(
        tab_line(" * * é😀\n\tz *z* z"),
        [
            t(Text, 13, "z "),
            t(Emphasis, 15, "*z*"),
            t(Text, 16, "z"),
            t(Text, 18, " z"),
        ]
    );
}

// Multi-byte text on the tab line: 'é' 9..11, ' ' 11, '*' 12, 'é' 13..15, '*' 15.
#[test]
fn multibyte_text_on_the_tab_line_around_the_markup() {
    assert_eq!(
        tab_line(" * * é\n\té *é* é"),
        [
            t(Text, 9, "é "),
            t(Emphasis, 12, "*é*"),
            t(Text, 13, "é"),
            t(Text, 16, " é"),
        ]
    );
}

// 'z' 9, ' ' 10, '*a **b** c*' 11..22: 'a ' 12..14, '**b**' 14..19, ' c' 19..21.
#[test]
fn nested_emphasis_after_the_tab() {
    assert_eq!(
        tab_line(" * * é\n\tz *a **b** c* z"),
        [
            t(Text, 9, "z "),
            t(Emphasis, 11, "*a **b** c*"),
            t(Text, 12, "a "),
            t(Strong, 14, "**b**"),
            t(Text, 16, "b"),
            t(Text, 19, " c"),
            t(Text, 22, " z"),
        ]
    );
}

// Inner list is ordered: "1. a\n" 0..5, "   1. b\n" 5..13, '\t' 13, 'z' 14.
// The outer item's content column is 3, the tab leaves one column.
#[test]
fn an_ordered_inner_list() {
    assert_eq!(
        tab_line("1. a\n   1. b\n\tz *z* z"),
        [
            t(Text, 14, "z "),
            t(Emphasis, 16, "*z*"),
            t(Text, 17, "z"),
            t(Text, 19, " z"),
        ]
    );
}

// The outer item's content column is 2, the tab leaves two columns: the
// shift is two bytes, not one. "- é\n" 0..5, "  1. b\n" 5..12, '\t' 12.
#[test]
fn a_shift_of_two_columns_when_the_outer_item_is_narrower() {
    assert_eq!(
        tab_line("- é\n  1. b\n\tz *z* z"),
        [
            t(Text, 13, "z "),
            t(Emphasis, 15, "*z*"),
            t(Text, 16, "z"),
            t(Text, 18, " z"),
        ]
    );
}

// " * * a\n" 0..7, "   * é\n" 7..15, '\t' 15, 'z' 16.
#[test]
fn a_three_space_indented_inner_marker() {
    assert_eq!(
        tab_line(" * * a\n   * é\n\tz *z* z"),
        [
            t(Text, 16, "z "),
            t(Emphasis, 18, "*z*"),
            t(Text, 19, "z"),
            t(Text, 21, " z"),
        ]
    );
}

#[test]
fn spaces_then_a_tab_in_the_indent() {
    // ' ' 8, '\t' 9, 'z' 10.
    assert_eq!(
        tab_line(" * * é\n \tz *z* z"),
        [
            t(Text, 10, "z "),
            t(Emphasis, 12, "*z*"),
            t(Text, 13, "z"),
            t(Text, 15, " z"),
        ]
    );
}

#[test]
fn two_spaces_then_a_tab_in_the_indent() {
    // ' ' 8, ' ' 9, '\t' 10, 'z' 11.
    assert_eq!(
        tab_line(" * * é\n  \tz *z* z"),
        [
            t(Text, 11, "z "),
            t(Emphasis, 13, "*z*"),
            t(Text, 14, "z"),
            t(Text, 16, " z"),
        ]
    );
}

// Line 2: '\t' 8 .. 'z' 15, '\n' 16; line 3: '\t' 17, 'w' 18.
#[test]
fn a_second_tab_indented_continuation_line_is_shifted_the_same() {
    assert_eq!(
        tab_line(" * * é\n\tz *z* z\n\tw *w* w"),
        [
            t(Text, 9, "z "),
            t(Emphasis, 11, "*z*"),
            t(Text, 12, "z"),
            t(Text, 14, " z"),
            t(SpanKind::Break, 16, "\n"),
            t(Text, 18, "w "),
            t(Emphasis, 20, "*w*"),
            t(Text, 21, "w"),
            t(Text, 23, " w"),
        ]
    );
}
