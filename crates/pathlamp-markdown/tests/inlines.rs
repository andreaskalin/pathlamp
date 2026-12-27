//! Inline spans: kinds, nesting, exact source ranges, breaks, literal
//! code, and the paragraph plain-text oracle.

mod common;

use common::{oracle_plain_text, plain_text, spans_of, verify_ranges};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn fixture(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(rel);
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

fn src<'a>(doc: &'a Document, s: &Span) -> &'a str {
    &doc.text.text()[s.source.start.offset..s.source.end.offset]
}

/// Compact shape: `kind"text"` for leaves, `kind[..]` for containers.
fn shape(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            let k = format!("{:?}", s.kind).to_lowercase();
            if s.children.is_empty() {
                format!("{k}{:?}", s.text)
            } else {
                format!("{k}[{}]", shape(&s.children))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn first_shape(md: &str) -> String {
    let doc = parse_str(md);
    shape(&doc.blocks[0].spans)
}

/// Every span (depth first) with its parent's source range.
fn walk<'a>(spans: &'a [Span], out: &mut Vec<&'a Span>) {
    for s in spans {
        out.push(s);
        walk(&s.children, out);
    }
}

fn all_spans(doc: &Document) -> Vec<&Span> {
    let mut out = Vec::new();
    for b in blocks_with_spans(&doc.blocks) {
        walk(&b.spans, &mut out);
    }
    out
}

fn blocks_with_spans(bs: &[Block]) -> Vec<&Block> {
    let mut out = Vec::new();
    for b in bs {
        if !b.spans.is_empty() {
            out.push(b);
        }
        out.extend(blocks_with_spans(&b.children));
    }
    out
}

#[test]
fn styles_parse_into_typed_nested_spans() {
    assert_eq!(
        first_shape("a *b* **c** ~~d~~ `e`"),
        r#"text"a " emphasis[text"b"] text" " strong[text"c"] text" " strike[text"d"] text" " code"e""#
    );
    assert_eq!(
        first_shape("*a **b ~~c~~** d*"),
        r#"emphasis[text"a " strong[text"b " strike[text"c"]] text" d"]"#
    );
}

#[test]
fn bold_and_italic_is_strong_with_emphasis_child() {
    let doc = parse_str("**bold *and italic***");
    let spans = &doc.blocks[0].spans;
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].kind, SpanKind::Strong);
    assert_eq!(spans[0].text, "");
    assert_eq!(spans[0].children[1].kind, SpanKind::Emphasis);
    assert_eq!(
        shape(spans),
        r#"strong[text"bold " emphasis[text"and italic"]]"#
    );
    assert_eq!(src(&doc, &spans[0]), "**bold *and italic***");
    assert_eq!(src(&doc, &spans[0].children[1]), "*and italic*");
}

#[test]
fn code_span_keeps_its_content_literal() {
    let doc = parse_str("`a * b` and ` **x** `");
    let spans = &doc.blocks[0].spans;
    assert_eq!(shape(spans), r#"code"a * b" text" and " code"**x**""#);
    assert!(spans.iter().all(|s| s.kind != SpanKind::Emphasis));
    assert_eq!(src(&doc, &spans[0]), "`a * b`");
    assert_eq!(spans[0].class.as_deref(), Some("code.inline"));
    // Double backticks; comrak strips one space at each end only.
    let doc = parse_str("`` a ` b `` and `  two  `");
    assert_eq!(
        shape(&doc.blocks[0].spans),
        r#"code"a ` b" text" and " code" two ""#
    );
    assert_eq!(src(&doc, &doc.blocks[0].spans[0]), "`` a ` b ``");
}

#[test]
fn hard_and_soft_break_ranges_are_their_raw_syntax() {
    let doc = parse_str("a\\\nb\nc");
    let spans = &doc.blocks[0].spans;
    let breaks: Vec<&Span> = spans.iter().filter(|s| s.kind == SpanKind::Break).collect();
    assert_eq!(breaks.len(), 2);
    assert_eq!(src(&doc, breaks[0]), "\\\n");
    assert_eq!(src(&doc, breaks[1]), "\n");
    assert_eq!(breaks[0].text, "\n");
    assert_eq!(breaks[1].text, "\n");
    let doc = parse_str("a  \nb\r\nc   \r\nd");
    let srcs: Vec<&str> = doc.blocks[0]
        .spans
        .iter()
        .filter(|s| s.kind == SpanKind::Break)
        .map(|s| src(&doc, s))
        .collect();
    assert_eq!(srcs, ["  \n", "\r\n", "   \r\n"]);
}

#[test]
fn a_break_says_whether_it_is_hard() {
    let doc = parse_str("a  \nb\\\nc\nd   \r\ne\r\nf");
    let hard: Vec<Option<bool>> = doc.blocks[0]
        .spans
        .iter()
        .filter(|s| s.kind == SpanKind::Break)
        .map(|s| s.hard)
        .collect();
    assert_eq!(
        hard,
        [Some(true), Some(true), Some(false), Some(true), Some(false)]
    );
    assert!(
        doc.blocks[0]
            .spans
            .iter()
            .filter(|s| s.kind != SpanKind::Break)
            .all(|s| s.hard.is_none())
    );
}

#[test]
fn escapes_and_entities_are_resolved_in_text_but_kept_in_source() {
    let doc = parse_str("\\*a\\* &amp; &copy; \\\\");
    let s = &doc.blocks[0].spans;
    assert_eq!(shape(s), r#"text"*a* & © \\""#);
    assert_eq!(src(&doc, &s[0]), "\\*a\\* &amp; &copy; \\\\");
}

#[test]
fn inline_html_is_a_literal_text_leaf_with_a_class() {
    let doc = parse_str("x <span>hi</span> y");
    let s = &doc.blocks[0].spans;
    assert_eq!(
        shape(s),
        r#"text"x " text"<span>" text"hi" text"</span>" text" y""#
    );
    assert_eq!(s[1].class.as_deref(), Some("html.inline"));
    assert_eq!(s[2].class, None);
    assert_eq!(src(&doc, &s[3]), "</span>");
}

#[test]
fn headings_get_spans_and_other_blocks_do_not() {
    let doc = parse_str("# Title *em*\n\n```\ncode *x*\n```\n\n---\n");
    assert_eq!(
        shape(&doc.blocks[0].spans),
        r#"text"Title " emphasis[text"em"]"#
    );
    assert!(doc.blocks[1].spans.is_empty());
    assert!(doc.blocks[2].spans.is_empty());
    let doc = parse_str("Set *ext*\nmore\n---\n");
    assert!(matches!(
        doc.blocks[0].kind,
        BlockKind::Heading { level: 2 }
    ));
    assert_eq!(
        shape(&doc.blocks[0].spans),
        r#"text"Set " emphasis[text"ext"] break"\n" text"more""#
    );
}

#[test]
fn spans_inside_quotes_and_lists_have_exact_ranges() {
    let doc = parse_str("> a *b*\n> c\n\n- x *y*\n  z\n");
    let spans = all_spans(&doc);
    let em: Vec<&str> = spans
        .iter()
        .filter(|s| s.kind == SpanKind::Emphasis)
        .map(|s| src(&doc, s))
        .collect();
    assert_eq!(em, ["*b*", "*y*"]);
    let brk: Vec<&str> = spans
        .iter()
        .filter(|s| s.kind == SpanKind::Break)
        .map(|s| src(&doc, s))
        .collect();
    assert_eq!(brk, ["\n", "\n"]);
}

fn corpus() -> Vec<String> {
    let mut paras: Vec<String> = fixture("markdown/inlines.md")
        .split("\n\n")
        .map(|p| p.trim_end_matches('\n').to_string())
        .collect();
    let crlf = fixture("markdown/inlines-crlf.md");
    paras.extend(crlf.split("\r\n\r\n").map(|p| p.to_string()));
    paras
}

#[test]
fn corpus_has_at_least_twenty_paragraphs() {
    assert!(corpus().len() >= 20);
}

#[test]
fn every_span_range_matches_its_own_source_on_the_corpus() {
    for md in corpus() {
        let doc = parse_str(&md);
        let paras = blocks_with_spans(&doc.blocks);
        assert_eq!(paras.len(), 1, "one paragraph: {md:?}");
        let b = paras[0];
        verify_ranges(&doc, &b.spans, (b.source.start.offset, b.source.end.offset))
            .unwrap_or_else(|e| panic!("{e}\n{md:?}"));
    }
    // The whole fixture files as one document, blocks and all.
    for f in ["markdown/inlines.md", "markdown/inlines-crlf.md"] {
        let doc = parse_str(&fixture(f));
        for b in blocks_with_spans(&doc.blocks) {
            verify_ranges(&doc, &b.spans, (b.source.start.offset, b.source.end.offset))
                .unwrap_or_else(|e| panic!("{e}\n{f}"));
        }
    }
}

#[test]
fn concatenated_span_text_is_the_paragraph_plain_text() {
    for md in corpus() {
        let doc = parse_str(&md);
        let got = spans_of(&doc);
        let want = oracle_plain_text(&md);
        assert_eq!(got.len(), want.len(), "{md:?}");
        for (g, w) in got.iter().zip(&want) {
            assert_eq!(plain_text(g), *w, "{md:?}");
        }
    }
}

#[test]
fn hostile_inline_nesting_is_capped_and_keeps_the_text() {
    let md = format!("{}x{}", "*a **b ".repeat(2000), "*".repeat(50));
    let doc = parse_str(&md);
    assert_eq!(doc.blocks.len(), 1);
    fn depth(s: &[Span]) -> usize {
        s.iter().map(|s| 1 + depth(&s.children)).max().unwrap_or(0)
    }
    assert!(depth(&doc.blocks[0].spans) <= pathlamp_markdown::MAX_SPAN_DEPTH + 1);
    assert_eq!(
        plain_text(&doc.blocks[0].spans),
        oracle_plain_text(&md).remove(0)
    );
}

#[test]
fn code_span_line_ending_is_one_space_for_lf_and_crlf() {
    let text_of = |md: &str| {
        let doc = parse_str(md);
        let spans = &doc.blocks[0].spans;
        let code = spans.iter().find(|s| s.kind == SpanKind::Code).unwrap();
        (code.text.clone(), src(&doc, code).to_string())
    };
    let lf = text_of("x ``` a\nb ```");
    let crlf = text_of("x ``` a\r\nb ```");
    assert_eq!(lf.0, "a b");
    assert_eq!(crlf.0, lf.0);
    assert_eq!(crlf.1, "``` a\r\nb ```");
    assert_eq!(text_of("`` ` \r\n``").0, "` ");
}
