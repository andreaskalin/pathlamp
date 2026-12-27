//! Property: in a nested list whose continuation lines start with a tab (or
//! spaces and a tab) and hold a mix of plain text and inline markup, every
//! leaf text covers exactly its own text, every marked-up span starts and
//! ends with its delimiters, siblings are in order and do not overlap, and a
//! child lies in its parent.
//!
//! Nothing is excluded: the generator makes no escapes, entities or HTML,
//! so a text and its source are the same bytes. (A text made only of `>` on
//! a lazy quote line is another story's; it is not generated here, because
//! no quote is.)

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Span, SpanKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// An opening of a nested list: the outer item, then the inner item whose
/// content the tab does not reach (or reaches exactly), ending in the text
/// of the inner item's first line and its line ending.
fn opening() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        3 => Just(" * * é\n"),
        2 => Just(" - - a\n"),
        2 => Just("1. a\n   1. é\n"),
        2 => Just("- é\n  1. b\n"),
        2 => Just(" * * a\n   * é\n"),
        1 => Just("* * é😀\n"),
        1 => Just("- a\n  - b\n"),
        1 => Just("- a\n  - b\n    - c\n"),
        1 => Just("- é\n\n  - b\n"),
    ]
}

fn indent() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        6 => Just("\t"),
        2 => Just(" \t"),
        1 => Just("  \t"),
        1 => Just("\t\t"),
    ]
}

/// A piece of a line: plain text, a space, markup (single or nested), and
/// stray delimiters that stay literal.
fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => "[a-z]{1,3}".boxed(),
        3 => Just(" ".to_string()).boxed(),
        2 => Just("é".to_string()).boxed(),
        1 => Just("😀".to_string()).boxed(),
        3 => "\\*[a-z]{1,2}\\*".boxed(),
        2 => "\\*\\*[a-z]{1,2}\\*\\*".boxed(),
        1 => "~~[a-z]{1,2}~~".boxed(),
        2 => "`[a-z]{1,2}`".boxed(),
        2 => "\\[[a-z]{1,2}\\]\\(u\\)".boxed(),
        1 => Just("![i](u)".to_string()).boxed(),
        1 => Just("<http://a.b>".to_string()).boxed(),
        1 => Just("*a **b** c*".to_string()).boxed(),
        2 => Just("*".to_string()).boxed(),
        1 => Just("z*".to_string()).boxed(),
    ]
}

fn body() -> impl Strategy<Value = String> {
    prop::collection::vec(piece(), 1..9).prop_map(|v| v.concat())
}

fn document() -> impl Strategy<Value = String> {
    (opening(), prop::collection::vec((indent(), body()), 1..4)).prop_map(|(open, lines)| {
        let tail: Vec<String> = lines.into_iter().map(|(i, b)| format!("{i}{b}")).collect();
        format!("{open}{}", tail.join("\n"))
    })
}

fn delimiters(kind: SpanKind) -> Option<(&'static str, &'static str)> {
    match kind {
        SpanKind::Strong => Some(("**", "**")),
        SpanKind::Strike => Some(("~~", "~~")),
        SpanKind::Code => Some(("`", "`")),
        SpanKind::Image => Some(("![", ")")),
        _ => None,
    }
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
        let covers = &src[a..e];
        if s.kind == SpanKind::Text && s.class.is_none() {
            prop_assert_eq!(covers, s.text.as_str(), "text/source in {:?}", input);
        }
        if let Some((open, close)) = delimiters(s.kind) {
            prop_assert!(
                covers.starts_with(open) && covers.ends_with(close),
                "{:?} covers {:?} in {:?}",
                s.kind,
                covers,
                input
            );
        }
        if s.kind == SpanKind::Emphasis {
            prop_assert!(
                (covers.starts_with('*') && covers.ends_with('*'))
                    || (covers.starts_with('_') && covers.ends_with('_')),
                "emphasis covers {covers:?} in {input:?}"
            );
        }
        if s.kind == SpanKind::Link {
            prop_assert!(
                (covers.starts_with('[') && covers.ends_with(')'))
                    || (covers.starts_with('<') && covers.ends_with('>')),
                "link covers {covers:?} in {input:?}"
            );
        }
        check_spans(src, &s.children, (a, e), input)?;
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
    fn spans_on_a_tab_indented_line_of_a_nested_list_hold_their_own_bytes(s in document()) {
        let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
        prop_assert!(!doc.parse_failed, "{:?}", s);
        let src = doc.text.text().to_string();
        check_blocks(&src, &doc.blocks, &s)?;
    }
}
