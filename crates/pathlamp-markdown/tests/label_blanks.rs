//! White space at the edge of a footnote's label is white space to what
//! asks for it: to formulas and to emphasis.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Span, SpanKind};
use pathlamp_text::TextStore;

/// The sources of the spans of `kind` in `md`.
fn sources(md: &str, kind: SpanKind) -> Vec<&str> {
    fn of_spans<'m>(md: &'m str, spans: &[Span], kind: SpanKind, out: &mut Vec<&'m str>) {
        for span in spans {
            if span.kind == kind {
                out.push(&md[span.source.start.offset..span.source.end.offset]);
            }
            of_spans(md, &span.children, kind, out);
        }
    }
    fn of_blocks<'m>(md: &'m str, blocks: &[Block], kind: SpanKind, out: &mut Vec<&'m str>) {
        for block in blocks {
            of_spans(md, &block.spans, kind, out);
            of_blocks(md, &block.children, kind, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{md:?}");
    let mut out = Vec::new();
    of_blocks(md, &doc.blocks, kind, &mut out);
    out
}

#[test]
fn a_formula_has_no_white_space_at_its_edge_in_a_label_either() {
    for space in ['\u{b}', '\u{c}', '\u{85}', '\u{a0}', '\u{2003}'] {
        let odd = |md: &str| md.replace('_', &space.to_string());
        for (md, formulas) in [
            ("w$[^$_]:$[0,1]$", &["$[0,1]$"][..]),
            ("[^_a]: b\n\n[^$_]$", &[]),
            ("[^_$_]: x\n\na[^_$_] b$", &[]),
            ("[^$_]: x $a$\n\n[^$_] b$ $c$", &["$a$", "$c$"]),
        ] {
            let md = odd(md);
            assert_eq!(sources(&md, SpanKind::Math), formulas, "{md:?}");
        }
    }
}

#[test]
fn a_reference_to_such_a_label_with_dollar_signs_is_one() {
    for md in [
        "[^\u{a0}$\u{a0}]: x\n\na[^\u{a0}$\u{a0}] b$",
        "[^\u{a0}$x$]: x [^\u{a0}$x$]\n\na[^\u{a0}$x$] b",
    ] {
        assert_eq!(sources(md, SpanKind::Math), [""; 0], "{md:?}");
        let label = &md[..md.find(']').unwrap() + 1];
        let links = sources(md, SpanKind::Link);
        assert_eq!(links, vec![label; md.matches(label).count() - 1], "{md:?}");
    }
}

#[test]
fn emphasis_does_not_end_after_white_space_beside_such_a_definition() {
    for space in ['\u{a0}', '\u{2003}'] {
        for md in ["[^_a]: b\n\n*[^_*]", "a [^_a]: b *[^_*]", "*[^_*]: b"] {
            let md = md.replace('_', &space.to_string());
            assert_eq!(sources(&md, SpanKind::Emphasis), [""; 0], "{md:?}");
        }
    }
}
