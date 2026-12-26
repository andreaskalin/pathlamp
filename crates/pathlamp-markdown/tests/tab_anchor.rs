//! Where a text span after a tab indent is placed when the same text
//! occurs elsewhere: on the line above, earlier on its own line, or twice
//! in a row. Every leaf text span covers exactly its own text, and the
//! spans of a paragraph are in order and do not overlap.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Span, SpanKind};
use pathlamp_text::TextStore;

fn leaves<'a>(spans: &'a [Span], out: &mut Vec<&'a Span>) {
    for s in spans {
        if s.children.is_empty() {
            out.push(s);
        } else {
            leaves(&s.children, out);
        }
    }
}

fn paragraph(bs: &[Block]) -> Option<&Block> {
    bs.iter()
        .rev()
        .find_map(|b| paragraph(&b.children).or((b.kind == BlockKind::Paragraph).then_some(b)))
}

/// The `(start, end, text)` of the text leaves of the last paragraph; each
/// is checked to cover exactly its text, and to start where or after the
/// one before ended.
fn texts(md: &str) -> Vec<(usize, usize, String)> {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let p = paragraph(&doc.blocks).expect("a paragraph");
    let mut all = Vec::new();
    leaves(&p.spans, &mut all);
    let mut prev = 0;
    let mut out = Vec::new();
    for s in all {
        let (a, e) = (s.source.start.offset, s.source.end.offset);
        assert!(
            prev <= a && a <= e,
            "{md:?}: {s:?} overlaps or is out of order"
        );
        prev = e;
        if s.kind == SpanKind::Text {
            assert_eq!(&md[a..e], s.text, "{md:?}: the span covers its text");
            out.push((a, e, s.text.clone()));
        }
    }
    out
}

/// The text spans equal to `text`.
fn of(md: &str, text: &str) -> Vec<(usize, usize)> {
    texts(md)
        .into_iter()
        .filter(|t| t.2 == text)
        .map(|t| (t.0, t.1))
        .collect()
}

#[test]
fn the_same_text_on_the_line_above_does_not_attract_the_span() {
    // Bytes: line 1 is 0..7 (`é` is 5..7), '\n' 7, "\tz*" 8..11, '\n' 11,
    // "\tz*" 12..15. comrak 0.55 had the start of both a byte late.
    let md = " * * é\n\tz*\n\tz*";
    assert_eq!(of(md, "z*"), [(9, 11), (13, 15)]);
}

#[test]
fn the_same_text_on_a_later_line_does_not_attract_the_span() {
    let md = " * * é\n\tz*\n\tz*\n\tz*";
    assert_eq!(of(md, "z*"), [(9, 11), (13, 15), (17, 19)]);
}

#[test]
fn a_text_repeated_on_its_own_line_keeps_each_occurrence() {
    // "z z" is one text span; "z" then "z" would be wrong.
    let md = " * * é\n\tz z";
    assert_eq!(of(md, "z z"), [(9, 12)]);
}

#[test]
fn two_equal_texts_in_a_row_get_different_ranges() {
    for md in [" * * é\n\tz*z*", "- a\n  - b\n\tz*z*"] {
        let t = texts(md);
        for w in t.windows(2) {
            assert!(w[0].1 <= w[1].0, "{md:?}: {w:?}");
        }
    }
}

#[test]
fn multibyte_text_before_a_tab_indented_span_is_safe() {
    for md in [
        "- é\n  - 😀\n\tz*",
        " * * 😀😀\n\t😀*",
        "- é\n  - é\n\té é *é*",
        " * * é\n\té*é",
    ] {
        texts(md);
    }
    assert_eq!(of("- é\n  - 😀\n\tz*", "z*"), [(15, 17)]);
}

#[test]
fn a_span_on_a_later_line_is_not_searched_for_on_the_line_above() {
    // The text on the second line is found on the second line, not at the
    // equal text that ends the first line.
    let md = " * * z*\n\tz*";
    assert_eq!(of(md, "z*"), [(5, 7), (9, 11)]);
}
