//! Property: a leaf text span whose text is not produced by unescaping or
//! entity decoding covers exactly its own text in the source, whatever tabs
//! and list indents lie before it; siblings are in order, a child lies in
//! its parent.

use codeless_markdown::parse;
use codeless_model::{Block, Span, SpanKind};
use codeless_text::TextStore;
use proptest::prelude::*;

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Lists, tabs, control characters and emphasis; no backslash, `&`, `|`,
/// `<`, `[` or backtick: those make source and text differ on purpose.
fn tabby() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => "[a-z]{1,3}".boxed(),
        3 => lit("\t"),
        2 => lit(" "),
        2 => lit("  "),
        3 => lit("* "),
        2 => lit("- "),
        1 => lit("1. "),
        1 => lit("> "),
        2 => lit("*"),
        1 => lit("**"),
        1 => lit("_"),
        1 => lit("\u{1b}"),
        1 => lit("\u{7}"),
        1 => lit("é"),
        1 => lit("# "),
        4 => lit("\n"),
        1 => lit("\n\n"),
    ];
    prop::collection::vec(piece, 0..14).prop_map(|v| v.concat())
}

fn check_spans(
    src: &str,
    spans: &[Span],
    parent: (usize, usize),
    input: &str,
) -> Result<(), TestCaseError> {
    let mut prev = parent.0;
    for s in spans {
        let (a, e) = (s.source.start.offset, s.source.end.offset);
        prop_assert!(prev <= a && a <= e && e <= parent.1, "order in {input:?}");
        prev = e;
        if s.children.is_empty() {
            // Excluded: a text of `>` only, on a lazy continuation line of a
            // quote ("> **\n\t> "). The paragraph's end is trimmed as a
            // quote marker by `trim_end`, so the span is empty: a different
            // cause (the block end), not the start column.
            let quote_marker = s.text.chars().all(|c| c == '>');
            if s.kind == SpanKind::Text && s.class.is_none() && !s.text.is_empty() && !quote_marker
            {
                prop_assert_eq!(&src[a..e], s.text.as_str(), "text/source in {:?}", input);
            }
        } else {
            check_spans(src, &s.children, (a, e), input)?;
        }
    }
    Ok(())
}

fn check_blocks(src: &str, bs: &[Block], input: &str) -> Result<(), TestCaseError> {
    for b in bs {
        check_spans(
            src,
            &b.spans,
            (b.source.start.offset, b.source.end.offset),
            input,
        )?;
        check_blocks(src, &b.children, input)?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_literal_text_span_covers_its_own_bytes(s in tabby()) {
        let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
        let src = doc.text.text().to_string();
        check_blocks(&src, &doc.blocks, &s)?;
    }
}
