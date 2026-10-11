//! The class a linked run keeps: the enclosing emphasis, strong or
//! strike when the link is inside one, else its own; the link is on the
//! run either way. The text and the position map do not depend on it.

mod common;

use codeless_layout::{Glyphs, Layout, LayoutOptions, layout};
use common::doc;

fn at(md: &str, w: usize) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), Glyphs::Unicode)
}

/// `(text, class, linked)` of every run of the first line.
fn runs(md: &str) -> Vec<(String, String, bool)> {
    at(md, 80).lines[0]
        .runs
        .iter()
        .map(|r| (r.text.clone(), r.class.clone(), r.link.is_some()))
        .collect()
}

fn class_of(md: &str, text: &str) -> String {
    runs(md)
        .into_iter()
        .find(|(t, ..)| t == text)
        .unwrap_or_else(|| panic!("no run {text:?} in {:?}", runs(md)))
        .1
}

#[test]
fn a_link_with_no_enclosing_span_is_the_link_class() {
    assert_eq!(class_of("[plain](a.md)", "plain"), "link");
    assert_eq!(
        class_of("<https://example.com>", "https://example.com"),
        "link"
    );
}

#[test]
fn a_link_inside_strong_keeps_strong() {
    let r = runs("**[inner](c.md)**");
    assert_eq!(r, vec![("inner".into(), "strong".into(), true)]);
}

#[test]
fn a_link_inside_emphasis_or_strike_keeps_it() {
    assert_eq!(class_of("*[inner](c.md)*", "inner"), "emphasis");
    assert_eq!(class_of("~~[inner](c.md)~~", "inner"), "strike");
}

#[test]
fn an_autolink_inside_strong_keeps_strong() {
    let r = runs("**<https://example.com>**");
    assert_eq!(r[0].1, "strong");
    assert!(r[0].2);
}

#[test]
fn emphasis_inside_a_link_is_the_emphasis_class_and_linked() {
    assert_eq!(
        runs("[**bold**](b.md)"),
        vec![("bold".into(), "strong".into(), true)]
    );
    assert_eq!(
        runs("[`code`](d.md)"),
        vec![("code".into(), "code.inline".into(), true)]
    );
}

#[test]
fn text_beside_a_link_is_as_before() {
    let r = runs("A [plain](a.md) and **loud**.");
    assert_eq!(
        r,
        vec![
            ("A ".into(), "text".into(), false),
            ("plain".into(), "link".into(), true),
            (" and ".into(), "text".into(), false),
            ("loud".into(), "strong".into(), false),
            (".".into(), "text".into(), false),
        ]
    );
}

#[test]
fn the_text_of_the_layout_does_not_depend_on_the_classes() {
    let md = "A [plain](a.md) and [**bold**](b.md) and **[inner](c.md)** and \
              [`code`](d.md) and [*em*](e.md) and ~~[struck](s.md)~~.";
    let l = at(md, 80);
    assert_eq!(
        common::texts(&l),
        vec!["A plain and bold and inner and code and em and struck."]
    );
}

#[test]
fn an_image_is_the_image_class() {
    let r = runs("see ![alt](x.png) here");
    assert!(
        r.iter().any(|(_, class, _)| class == "image"),
        "no image run in {r:?}"
    );
}

/// A generated document's link is a span with no children (a directory
/// listing's entry): it is the link class too.
#[test]
fn a_link_span_with_no_children_is_the_link_class() {
    use codeless_model::{Document, Link, LinkKind, Span, SpanKind};
    use codeless_text::TextStore;

    let mut document = Document::from_text("gen", TextStore::from_bytes(b"entry"));
    let source = document.blocks[0].source;
    document.blocks[0].spans = vec![
        Span::new(SpanKind::Link, source, "entry").with_link(Link::new("a.md", LinkKind::Explicit)),
    ];
    let laid = layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
    let run = &laid.lines[0].runs[0];
    assert_eq!(
        (run.text.as_str(), run.class.as_str(), run.link.is_some()),
        ("entry", "link", true)
    );
}
