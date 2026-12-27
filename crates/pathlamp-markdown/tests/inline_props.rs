//! Property tests of the inline spans: never panic, valid nested ranges,
//! reproducible ids, exact source shapes and the plain-text oracle.

mod common;

use common::{oracle_plain_text, plain_text, spans_of, verify_ranges};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document, Span};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Inline-ish markdown that stays clear of what this story does not model
/// (links, images, tabs and quote markers: see the crate docs).
fn inlineish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => "[a-z]{1,4}".boxed(),
        2 => lit(" "),
        2 => lit("*"),
        2 => lit("_"),
        2 => lit("**"),
        1 => lit("__"),
        2 => lit("~~"),
        1 => lit("~"),
        2 => lit("`"),
        1 => lit("``"),
        2 => lit("\\"),
        1 => lit("&amp;"),
        1 => lit("&copy;"),
        1 => lit("<b>"),
        1 => lit("</b>"),
        1 => lit("  "),
        3 => lit("\n"),
        1 => lit("\r\n"),
        1 => lit("  \n"),
        1 => lit("\\\n"),
        1 => lit("\n\n"),
        1 => lit("# "),
        1 => lit("- "),
        1 => lit("é"),
        1 => lit("日本"),
        1 => lit("😀"),
    ];
    prop::collection::vec(piece, 0..24).prop_map(|v| v.concat())
}

/// Everything, tabs and quote markers included, for validity only.
fn nasty() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => inlineish().boxed(),
        1 => lit("\t"),
        1 => lit("> "),
        1 => lit(">"),
        1 => lit("["),
        1 => lit("](x)"),
        1 => lit("![a](b)"),
        1 => lit("[a](\nb)"),
        1 => lit("![a](b\r\n\"t\")"),
        1 => lit("[a][\nr]"),
        1 => lit("\n\n[r]: /r\n\n"),
        1 => lit("- [ ]\n"),
        1 => lit("- [x]\r\n\r\n  [z]: /z\r\n"),
        1 => lit("`p\nq`"),
        1 => lit("<http://a.b>"),
        1 => lit("www.x.com"),
        1 => lit("[^1]"),
        1 => lit("    "),
        1 => any::<String>().boxed(),
    ];
    prop::collection::vec(piece, 0..12).prop_map(|v| v.concat())
}

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

/// Ranges valid, on boundaries, consistent with the store, in order, and
/// inside the parent.
fn check_span_ranges(
    doc: &Document,
    spans: &[Span],
    parent: (usize, usize),
) -> Result<(), TestCaseError> {
    let text = doc.text.text();
    let mut prev = parent.0;
    for s in spans {
        let (a, e) = (s.source.start, s.source.end);
        prop_assert!(prev <= a.offset, "siblings overlap or are out of order");
        prop_assert!(a.offset <= e.offset && e.offset <= parent.1);
        prop_assert!(text.is_char_boundary(a.offset) && text.is_char_boundary(e.offset));
        prop_assert_eq!(doc.text.offset_to_pos(a.offset).unwrap(), a);
        prop_assert_eq!(doc.text.offset_to_pos(e.offset).unwrap(), e);
        prev = e.offset;
        check_span_ranges(doc, &s.children, (a.offset, e.offset))?;
    }
    Ok(())
}

fn check_blocks(doc: &Document, bs: &[Block]) -> Result<(), TestCaseError> {
    for b in bs {
        check_span_ranges(doc, &b.spans, (b.source.start.offset, b.source.end.offset))?;
        check_blocks(doc, &b.children)?;
    }
    Ok(())
}

fn check_ids(bs: &[Block], ids: &mut Vec<String>) {
    for b in bs {
        ids.push(b.id.clone());
        check_ids(&b.children, ids);
    }
}

fn valid_and_reproducible(md: &str) -> Result<Document, TestCaseError> {
    let doc = parse_str(md);
    check_blocks(&doc, &doc.blocks)?;
    let mut ids = Vec::new();
    check_ids(&doc.blocks, &mut ids);
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    prop_assert_eq!(unique.len(), ids.len());
    prop_assert_eq!(&parse_str(md), &doc, "parse is reproducible");
    Ok(doc)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn spans_are_valid_nested_ordered_and_reproducible(md in nasty()) {
        valid_and_reproducible(&md)?;
    }

    #[test]
    fn span_sources_have_the_shape_of_their_kind(md in inlineish()) {
        let doc = valid_and_reproducible(&md)?;
        fn go(doc: &Document, bs: &[Block]) -> Result<(), TestCaseError> {
            for b in bs {
                if !b.spans.is_empty() {
                    let r = verify_ranges(doc, &b.spans, (b.source.start.offset, b.source.end.offset));
                    prop_assert!(r.is_ok(), "{:?}", r);
                }
                go(doc, &b.children)?;
            }
            Ok(())
        }
        go(&doc, &doc.blocks)?;
    }

    #[test]
    fn no_span_text_holds_a_carriage_return_when_all_cr_are_in_crlf_pairs(md in inlineish()) {
        let md = md.replace('\r', "").replace('\n', "\r\n");
        let doc = valid_and_reproducible(&md)?;
        fn go(spans: &[Span]) -> bool {
            spans.iter().all(|s| !s.text.contains('\r') && go(&s.children))
        }
        for spans in spans_of(&doc) {
            prop_assert!(go(&spans), "{:?}", spans);
        }
    }

    #[test]
    fn span_text_concatenates_to_the_plain_text_of_the_paragraph(md in inlineish()) {
        let doc = valid_and_reproducible(&md)?;
        let got = spans_of(&doc);
        let want = oracle_plain_text(&md);
        prop_assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            prop_assert_eq!(&plain_text(g), w);
        }
    }
}
