//! A footnote's reference in what is nested deeper than the model goes: it
//! stands there as it is written, plain text and no link. An image's
//! alternative text leaves it out, however deep it is.

use pathlamp_markdown::{MAX_SPAN_DEPTH, parse};
use pathlamp_model::{Block, Document, LinkKind, Span, SpanKind};
use pathlamp_text::TextStore;

const NOTE: &str = "\n\n[^n]: note\n";

fn parse_str(md: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{md:?}");
    doc
}

/// How long what opens one level is, and what closes it.
const LEVEL: usize = 3;

/// `inner` in `levels` of emphasis, `*` and `_` by turns, each with a word of
/// its own at both ends.
fn deep(levels: usize, inner: &str) -> String {
    let marks = || ['*', '_'].into_iter().cycle().take(levels);
    let open: String = marks().map(|mark| format!("{mark}a ")).collect();
    let mut close: Vec<String> = marks().map(|mark| format!(" a{mark}")).collect();
    close.reverse();
    format!("{open}{inner}{}", close.concat())
}

/// What is shown of [`deep`], with `inner` shown of what is in it.
fn words(levels: usize, inner: &str) -> String {
    format!("{}{inner}{}", "a ".repeat(levels), " a".repeat(levels))
}

/// The spans with no children, in order.
fn leaves(spans: &[Span]) -> Vec<&Span> {
    spans
        .iter()
        .flat_map(|span| match span.children.is_empty() {
            true => vec![span],
            false => leaves(&span.children),
        })
        .collect()
}

/// The text of the first block that has spans or cells.
fn shown(blocks: &[Block]) -> String {
    let block = &blocks[0];
    let cells = block.rows.iter().flatten();
    let spans: Vec<&Span> = leaves(&block.spans)
        .into_iter()
        .chain(cells.flat_map(|cell| leaves(cell)))
        .collect();
    match spans.is_empty() {
        true => shown(&block.children),
        false => spans.iter().map(|span| span.text.as_str()).collect(),
    }
}

fn source<'d>(doc: &'d Document, span: &Span) -> &'d str {
    &doc.text.text()[span.source.start.offset..span.source.end.offset]
}

#[test]
fn the_reference_is_shown_however_deep_it_is() {
    for levels in [15, 16, 17, 40] {
        let line = deep(levels, "x[^n]");
        let doc = parse_str(&format!("{line}{NOTE}"));
        let spans = leaves(&doc.blocks[0].spans);
        let text: String = spans.iter().map(|span| span.text.as_str()).collect();
        assert_eq!(text, words(levels, "x[^n]"), "{levels}");
        let footnotes = doc.links().filter(|l| l.kind == LinkKind::Footnote);
        if levels <= MAX_SPAN_DEPTH {
            let link = spans.iter().find(|span| span.kind == SpanKind::Link);
            let link = link.expect("a link");
            assert_eq!(source(&doc, link), "[^n]", "{levels}");
            assert_eq!(link.source.start.offset, levels * LEVEL + 1, "{levels}");
            assert_eq!(footnotes.count(), 1, "{levels}");
        } else {
            // One text: the first emphasis that the model has no room for.
            let holds = |span: &&&Span| span.text.contains("[^n]");
            let leaf = spans.iter().find(holds).expect("the reference");
            let at = (leaf.source.start.offset, leaf.source.end.offset);
            let cut = MAX_SPAN_DEPTH * LEVEL;
            assert_eq!(at, (cut, line.len() - cut), "{levels}");
            assert_eq!(leaf.text, words(levels - MAX_SPAN_DEPTH, "x[^n]"));
            assert_eq!(leaf.kind, SpanKind::Text, "{levels}");
            assert_eq!(footnotes.count(), 0, "{levels}");
        }
    }
}

#[test]
fn a_reference_in_a_link_that_is_too_deep_is_shown() {
    let line = deep(MAX_SPAN_DEPTH, "[w[^n]](u)");
    let doc = parse_str(&format!("{line}{NOTE}"));
    let spans = leaves(&doc.blocks[0].spans);
    let link = spans.iter().find(|span| source(&doc, span) == "[w[^n]](u)");
    assert_eq!(link.expect("the link").text, "w[^n]");
}

#[test]
fn a_reference_is_shown_deep_in_a_heading_a_list_and_a_table_cell() {
    let inner = deep(40, "x[^n]");
    for md in [
        format!("# {inner}"),
        format!("- {inner}"),
        format!("| {inner} |\n|---|"),
    ] {
        let doc = parse_str(&format!("{md}{NOTE}"));
        assert_eq!(shown(&doc.blocks), words(40, "x[^n]"), "{md:?}");
    }
}

/// Without a definition it is text to comrak, and was shown already.
#[test]
fn a_reference_is_shown_deep_beside_one_without_a_footnote() {
    let doc = parse_str(&format!("{}{NOTE}", deep(40, "x[^n] y[^m]")));
    assert_eq!(shown(&doc.blocks), words(40, "x[^n] y[^m]"));
}

#[test]
fn an_alternative_text_leaves_the_reference_out_however_deep() {
    for levels in [0, 16, 18, 40] {
        for (inner, text, alt) in [
            (
                "![a[^n]](i.png) b[^n]".to_string(),
                "a b[^n]".to_string(),
                "a".to_string(),
            ),
            (
                format!("![{}](i.png)", deep(levels, "x[^n]")),
                words(levels, "x"),
                words(levels, "x"),
            ),
        ] {
            let doc = parse_str(&format!("{}{NOTE}", deep(levels, &inner)));
            assert_eq!(
                shown(&doc.blocks),
                words(levels, &text),
                "{levels}: {inner:?}"
            );
            for image in doc.links().filter(|l| l.kind != LinkKind::Footnote) {
                assert_eq!(image.title.as_deref(), Some(alt.as_str()), "{inner:?}");
            }
        }
    }
}

/// The image is within what the model holds, and the reference is not.
#[test]
fn a_shallow_image_leaves_out_a_reference_that_is_too_deep() {
    let md = format!("![{}](u)", deep(20, "x[^n]"));
    let doc = parse_str(&format!("{md}{NOTE}"));
    assert_eq!(shown(&doc.blocks), words(20, "x"));
}
