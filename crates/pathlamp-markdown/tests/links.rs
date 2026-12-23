//! Links, images, autolinks and footnote references: kinds, targets,
//! ids, spans and exact source ranges.

mod common;

use common::verify_ranges;
use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document, Link, LinkKind, Span, SpanKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn parse_str(s: &str) -> Document {
    parse("t.md", TextStore::from_bytes(s.as_bytes()))
}

fn fixture() -> String {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/markdown/links.md");
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

fn src<'a>(doc: &'a Document, s: &Span) -> &'a str {
    &doc.text.text()[s.source.start.offset..s.source.end.offset]
}

fn link_spans<'a>(spans: &'a [Span], out: &mut Vec<&'a Span>) {
    for s in spans {
        if s.link.is_some() {
            out.push(s);
        }
        link_spans(&s.children, out);
    }
}

fn block_link_spans<'a>(bs: &'a [Block], out: &mut Vec<&'a Span>) {
    for b in bs {
        link_spans(&b.spans, out);
        block_link_spans(&b.children, out);
    }
}

fn spans_with_links(doc: &Document) -> Vec<&Span> {
    let mut out = Vec::new();
    block_link_spans(&doc.blocks, &mut out);
    out
}

/// `(kind, target)` of every link, in document order.
fn links(md: &str) -> Vec<(LinkKind, String)> {
    parse_str(md)
        .links()
        .map(|l| (l.kind, l.target.clone()))
        .collect()
}

#[test]
fn explicit_link_is_a_container_with_target_and_title() {
    let doc = parse_str("a [text](https://x.y/z \"The title\") b");
    let spans = spans_with_links(&doc);
    assert_eq!(spans.len(), 1);
    let s = spans[0];
    assert_eq!(s.kind, SpanKind::Link);
    assert_eq!(src(&doc, s), "[text](https://x.y/z \"The title\")");
    assert_eq!(s.children.len(), 1);
    assert_eq!(s.children[0].text, "text");
    let l = s.link.as_ref().unwrap();
    assert_eq!(l.kind, LinkKind::Explicit);
    assert_eq!(l.target, "https://x.y/z");
    assert_eq!(l.title.as_deref(), Some("The title"));
    assert_eq!(l.id, "l1");
}

#[test]
fn link_text_keeps_nested_emphasis_and_code() {
    let doc = parse_str("[a *b* `c`](u)");
    let s = spans_with_links(&doc)[0];
    let kinds: Vec<_> = s.children.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            SpanKind::Text,
            SpanKind::Emphasis,
            SpanKind::Text,
            SpanKind::Code
        ]
    );
}

#[test]
fn reference_links_full_collapsed_and_shortcut() {
    let md = "[a][r] [r][] [r]\n\n[r]: /target \"T\"\n";
    let doc = parse_str(md);
    let spans = spans_with_links(&doc);
    assert_eq!(spans.len(), 3);
    for s in &spans {
        let l = s.link.as_ref().unwrap();
        assert_eq!(l.kind, LinkKind::Reference);
        assert_eq!(l.target, "/target");
        assert_eq!(l.title.as_deref(), Some("T"));
    }
    assert_eq!(src(&doc, spans[0]), "[a][r]");
    assert_eq!(src(&doc, spans[1]), "[r][]");
    assert_eq!(src(&doc, spans[2]), "[r]");
}

#[test]
fn reference_without_definition_is_plain_text() {
    let doc = parse_str("[a][nope] and [nope] and [nope][]\n");
    assert_eq!(doc.links().count(), 0);
    assert!(
        doc.blocks[0]
            .spans
            .iter()
            .all(|s| s.kind == SpanKind::Text && s.link.is_none())
    );
}

#[test]
fn angle_and_bare_autolinks_are_both_autolinks() {
    let md = "<https://a.b/c> https://d.e/f www.g.h and <me@x.org>\n";
    let got = links(md);
    assert_eq!(
        got,
        [
            (LinkKind::Autolink, "https://a.b/c".to_string()),
            (LinkKind::Autolink, "https://d.e/f".to_string()),
            (LinkKind::Autolink, "http://www.g.h".to_string()),
            (LinkKind::Autolink, "mailto:me@x.org".to_string()),
        ]
    );
    let doc = parse_str(md);
    let spans = spans_with_links(&doc);
    assert_eq!(src(&doc, spans[0]), "<https://a.b/c>");
    assert_eq!(src(&doc, spans[1]), "https://d.e/f");
    assert_eq!(src(&doc, spans[2]), "www.g.h");
}

#[test]
fn inline_image_carries_source_and_alt_text_as_title() {
    let doc = parse_str("x ![the *alt* text](img/a.png \"real\") y");
    let spans = spans_with_links(&doc);
    assert_eq!(spans.len(), 1);
    let s = spans[0];
    assert_eq!(s.kind, SpanKind::Image);
    assert_eq!(src(&doc, s), "![the *alt* text](img/a.png \"real\")");
    let l = s.link.as_ref().unwrap();
    assert_eq!(l.kind, LinkKind::Explicit);
    assert_eq!(l.target, "img/a.png");
    assert_eq!(l.title.as_deref(), Some("the alt text"));
}

#[test]
fn image_inside_a_link_yields_two_links_in_order() {
    let got = links("[![b](i.svg)](https://x.y)");
    assert_eq!(
        got,
        [
            (LinkKind::Explicit, "https://x.y".to_string()),
            (LinkKind::Explicit, "i.svg".to_string()),
        ]
    );
}

#[test]
fn footnote_reference_is_a_leaf_link_with_the_footnote_id() {
    let doc = parse_str("Text[^n] more.\n\n[^n]: body\n");
    let spans = spans_with_links(&doc);
    assert_eq!(spans.len(), 1);
    let s = spans[0];
    assert_eq!(s.kind, SpanKind::Link);
    assert_eq!(s.class.as_deref(), Some("footnote.ref"));
    assert!(s.children.is_empty());
    assert_eq!(src(&doc, s), "[^n]");
    let l = s.link.as_ref().unwrap();
    assert_eq!(l.kind, LinkKind::Footnote);
    assert_eq!(l.target, "n");
}

#[test]
fn footnote_reference_without_definition_is_plain_text() {
    assert_eq!(parse_str("Text[^gone] more.\n").links().count(), 0);
}

#[test]
fn links_in_all_block_kinds_have_unique_ids_in_document_order() {
    let doc = parse_str(&fixture());
    let ids: Vec<&str> = doc.links().map(|l: &Link| l.id.as_str()).collect();
    let expected: Vec<String> = (1..=ids.len()).map(|i| format!("l{i}")).collect();
    assert_eq!(ids, expected);
    let kinds: Vec<_> = doc.links().map(|l| l.kind).collect();
    use LinkKind::*;
    assert_eq!(
        kinds,
        [
            Explicit, Explicit, Reference, Reference, Reference, Autolink, Autolink, Autolink,
            Explicit, Explicit, Explicit, Footnote, Explicit, Explicit,
        ]
    );
}

#[test]
fn fixture_link_ranges_are_exact() {
    let doc = parse_str(&fixture());
    fn go(doc: &Document, bs: &[Block]) {
        for b in bs {
            if !b.spans.is_empty() {
                let r = verify_ranges(doc, &b.spans, (b.source.start.offset, b.source.end.offset));
                assert!(r.is_ok(), "{r:?}");
            }
            go(doc, &b.children);
        }
    }
    go(&doc, &doc.blocks);
}

fn piece() -> impl Strategy<Value = String> {
    let lit = |s: &'static str| Just(s.to_string()).boxed();
    prop_oneof![
        3 => "[a-z]{1,4}".boxed(),
        2 => lit(" "),
        2 => lit("["),
        2 => lit("]"),
        2 => lit("("),
        2 => lit(")"),
        2 => lit("]("),
        1 => lit("!"),
        1 => lit("*"),
        1 => lit("`"),
        1 => lit("\\"),
        1 => lit("<https://a.b>"),
        1 => lit("https://c.d"),
        1 => lit("www.e.f"),
        1 => lit("[^1]"),
        1 => lit("[^1]: n\n\n"),
        1 => lit("[a]: /u\n\n"),
        1 => lit("[a]"),
        1 => lit("[a][]"),
        1 => lit("\n"),
        1 => lit("\n\n"),
        1 => lit("> "),
        1 => lit("- "),
        1 => lit("é"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn link_ids_are_unique_ranges_valid_and_count_matches(
        md in prop::collection::vec(piece(), 0..24).prop_map(|v| v.concat())
    ) {
        let doc = parse_str(&md);
        let ids: Vec<&str> = doc.links().map(|l| l.id.as_str()).collect();
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        prop_assert_eq!(unique.len(), ids.len());
        prop_assert!(ids.iter().all(|i| !i.is_empty()));
        let spans = spans_with_links(&doc);
        prop_assert_eq!(spans.len(), ids.len());
        let text = doc.text.text();
        for s in spans {
            let (a, e) = (s.source.start, s.source.end);
            prop_assert!(a.offset <= e.offset && e.offset <= text.len());
            prop_assert!(text.is_char_boundary(a.offset) && text.is_char_boundary(e.offset));
            prop_assert_eq!(doc.text.offset_to_pos(a.offset).unwrap(), a);
            prop_assert_eq!(doc.text.offset_to_pos(e.offset).unwrap(), e);
        }
    }
}

/// The pieces of the alt text of the one image of `md`: kind, text and
/// source of each. Checks that the image has no text of its own.
fn alt(md: &str) -> Vec<(SpanKind, String, String)> {
    let doc = parse_str(md);
    let spans = spans_with_links(&doc);
    let image = spans.iter().find(|s| s.kind == SpanKind::Image).unwrap();
    assert_eq!(image.text, "", "{md:?}");
    image
        .children
        .iter()
        .inspect(|s| assert!(s.children.is_empty() && s.link.is_none(), "{s:?}"))
        .map(|s| (s.kind, s.text.clone(), src(&doc, s).to_string()))
        .collect()
}

/// Checks the pieces of the alt text of the one image of `md`.
fn check_alt(md: &str, want: &[(SpanKind, &str, &str)]) {
    let want: Vec<_> = want
        .iter()
        .map(|&(kind, text, source)| (kind, text.to_string(), source.to_string()))
        .collect();
    assert_eq!(alt(md), want, "{md:?}");
}

#[test]
fn an_image_holds_its_alt_text_as_leaves() {
    use SpanKind::{Break, Code, Text};
    check_alt(
        "x ![a *b **c*** `d`](y)",
        &[
            (Text, "a ", "a "),
            (Text, "b ", "b "),
            (Text, "c", "c"),
            (Text, " ", " "),
            (Code, "d", "`d`"),
        ],
    );
    check_alt(
        "![[l&amp;](l) <xy:z> ![i](i)<b>  \nc](y)",
        &[
            (Text, "l&", "l&amp;"),
            (Text, " ", " "),
            (Text, "xy:z", "xy:z"),
            (Text, " ", " "),
            (Text, "i", "i"),
            (Text, "<b>", "<b>"),
            (Break, "\n", "  \n"),
            (Text, "c", "c"),
        ],
    );
    check_alt("![](y)", &[]);
}

#[test]
fn a_footnote_reference_in_alt_text_is_dropped() {
    use SpanKind::Text;
    check_alt(
        "![a[^r]b](y)\n\n[^r]: c",
        &[(Text, "a", "a"), (Text, "b", "b")],
    );
}

#[test]
fn alt_text_in_a_table_cell_has_its_places_past_an_escaped_pipe() {
    use SpanKind::{Code, Text};
    let doc = parse_str("| h |\n|---|\n| ![a\\|`b\\|c`*d*](y) |\n");
    let image = &doc.blocks[0].rows[1][0][0];
    let got: Vec<_> = image
        .children
        .iter()
        .map(|s| (s.kind, s.text.as_str(), src(&doc, s)))
        .collect();
    assert_eq!(
        got,
        [
            (Text, "a|", "a\\|"),
            (Code, "b|c", "`b\\|c`"),
            (Text, "d", "d")
        ]
    );
}

/// Images nested deeper than containers are kept.
#[test]
fn deeply_nested_alt_text_is_kept_whole() {
    let depth = 40;
    let md = format!("{}x{}", "![a".repeat(depth), "b](y)".repeat(depth));
    let text: String = alt(&md).into_iter().map(|(_, text, _)| text).collect();
    let want = format!("{}x{}", "a".repeat(depth), "b".repeat(depth));
    assert_eq!(text, want);
}

/// The positions the parser gives after escaped pipes and a wide character
/// are off: the pieces of the alt text have no source of their
/// own, and the cell must not lose its image for that.
#[test]
fn an_image_in_a_table_cell_whose_pieces_have_no_places_is_kept() {
    let doc = parse_str("| h |\n|---|\n| ![\\|\\|世*x*](y) |\n");
    let image = &doc.blocks[0].rows[1][0][0];
    assert_eq!(image.kind, SpanKind::Image);
    assert_eq!(src(&doc, image), "![\\|\\|世*x*](y)");
    let pieces: Vec<_> = image.children.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(pieces, ["||世x"]);
}
