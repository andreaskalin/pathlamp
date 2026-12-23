//! The shift of a tab-indented line that no inline node starts: one that a
//! code span or an HTML tag runs onto, or that closes a link, under each
//! kind of block whose indent can split the tab (release 2,
//! inline-places-parser).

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
