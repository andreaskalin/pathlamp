//! A text span after a tab that is a list item's whole indent starts at its
//! first byte: comrak 0.55 counted the columns of such a line in expanded
//! columns, and the start must not be one byte late.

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
    bs.iter().find_map(|b| {
        if b.kind == BlockKind::Paragraph {
            Some(b)
        } else {
            paragraph(&b.children)
        }
    })
}

/// The offsets `[start, end)` of the last text span of the paragraph.
fn last_text(md: &str) -> ((usize, usize), String) {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let p = paragraph(&doc.blocks).expect("a paragraph");
    let mut all = Vec::new();
    leaves(&p.spans, &mut all);
    let s = all
        .iter()
        .rfind(|s| s.kind == SpanKind::Text)
        .expect("a text span");
    ((s.source.start.offset, s.source.end.offset), s.text.clone())
}

#[test]
fn text_after_a_tab_indent_with_an_escape_covers_the_escape_and_the_rest() {
    // Bytes: ' '0 '*'1 ' '2 '*'3 ' '4 'é'5..7 '\n'7 '\t'8 ESC 9 '*'10.
    let md = " * * é\n\t\u{1b}*";
    let (range, text) = last_text(md);
    assert_eq!(text, "\u{1b}*");
    assert_eq!(range, (9, 11), "the span covers the bytes of {text:?}");
}

#[test]
fn text_after_a_tab_indent_covers_all_its_bytes() {
    let md = " * * é\n\tz*";
    let (range, text) = last_text(md);
    assert_eq!(text, "z*");
    assert_eq!(range, (9, 11), "the span covers the bytes of {text:?}");
}

#[test]
fn a_single_character_after_a_tab_indent_is_not_an_empty_span() {
    let md = " * * é\n\tz";
    let (range, text) = last_text(md);
    assert_eq!(text, "z");
    assert_eq!(range, (9, 10), "the span covers the bytes of {text:?}");
}

#[test]
fn a_control_character_after_a_tab_indent_is_not_an_empty_span() {
    let md = " * * é\n\t\u{1b}";
    let (range, text) = last_text(md);
    assert_eq!(text, "\u{1b}");
    assert_eq!(range, (9, 10), "the span covers the bytes of {text:?}");
}
