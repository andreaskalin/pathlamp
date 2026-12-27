//! A `>` on a lazy continuation line of a quote's paragraph is text and keeps
//! its source; a quote's last marker with nothing after it is still trimmed.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn find<'a>(bs: &'a [Block], pred: &dyn Fn(&Block) -> bool) -> Option<&'a Block> {
    bs.iter().find_map(|b| {
        if pred(b) {
            Some(b)
        } else {
            find(&b.children, pred)
        }
    })
}

fn gt_text(spans: &[Span]) -> Option<&Span> {
    spans
        .iter()
        .find(|s| s.kind == SpanKind::Text && s.text == ">")
}

/// Siblings in order, children within parents, for blocks and spans.
fn assert_sound(bs: &[Block], parent: (usize, usize)) {
    let mut prev = parent.0;
    for b in bs {
        let (s, e) = (b.source.start.offset, b.source.end.offset);
        assert!(prev <= s && s <= e && e <= parent.1, "block order: {b:#?}");
        prev = e;
        let mut sp = s;
        for x in &b.spans {
            let (a, z) = (x.source.start.offset, x.source.end.offset);
            assert!(sp <= a && a <= z && z <= e, "span order: {x:#?}");
            sp = z;
        }
        assert_sound(&b.children, (s, e));
    }
}

/// `>` is the only text equal to `>`; it must cover the byte at `at`.
fn check_gt(src: &str, at: usize) {
    let doc = parse_str(src);
    assert_sound(&doc.blocks, (0, src.len()));
    let p = find(&doc.blocks, &|b| gt_text(&b.spans).is_some()).expect("a paragraph with `>`");
    let t = gt_text(&p.spans).unwrap();
    assert_eq!(
        (t.source.start.offset, t.source.end.offset),
        (at, at + 1),
        "{src:?}"
    );
    assert!(p.source.end.offset > at, "paragraph reaches the `>`");
}

#[test]
fn lone_gt_after_a_tab_on_a_lazy_line_keeps_its_byte() {
    // "> **\n\t> ": the `>` is byte 6 (`>`, ` `, `*`, `*`, `\n`, `\t`, `>`).
    check_gt("> **\n\t> ", 6);
}

#[test]
fn lone_gt_after_a_tab_on_a_lazy_line_after_plain_text() {
    check_gt("> a\n\t>", 5);
}

#[test]
fn lone_gt_on_a_lazy_line_of_a_nested_quote() {
    check_gt("> > a\n\t>", 7);
}

#[test]
fn lone_gt_on_a_lazy_line_of_a_list_in_a_quote() {
    check_gt("> - a\n\t>", 7);
}

#[test]
fn a_list_item_may_end_in_gt() {
    let doc = parse_str("- a>");
    let p = find(&doc.blocks, &|b| matches!(b.kind, BlockKind::Paragraph)).unwrap();
    assert_eq!((p.source.start.offset, p.source.end.offset), (2, 4));
    assert_eq!(p.spans[0].text, "a>");
}
