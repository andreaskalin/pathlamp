//! Outline: order, levels, GitHub slugs, positions.

use pathlamp_markdown::{Heading, outline, parse};
use pathlamp_model::Document;
use pathlamp_text::TextStore;
use std::path::Path;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn slugs(md: &str) -> Vec<String> {
    outline(&parse_str(md))
        .into_iter()
        .map(|h| h.slug)
        .collect()
}

fn fixture() -> Document {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/markdown/outline.md");
    parse(
        "outline.md",
        TextStore::from_bytes(&std::fs::read(p).unwrap()),
    )
}

#[test]
fn levels_and_text_follow_document_order() {
    let hs = outline(&parse_str("# A\n\ntext\n\n### B *c* `d`\n\n## E\n"));
    let got: Vec<(u8, &str)> = hs.iter().map(|h| (h.level, h.text.as_str())).collect();
    assert_eq!(got, [(1, "A"), (3, "B c d"), (2, "E")]);
}

#[test]
fn a_document_without_headings_has_an_empty_outline() {
    assert!(outline(&parse_str("just text\n")).is_empty());
    assert!(outline(&parse_str("")).is_empty());
}

#[test]
fn slugs_match_github_for_a_set_of_headings() {
    // Expected slugs follow github-slugger: lowercase, drop everything
    // but letters, marks, numbers, `-`, `_` and space; space to `-`.
    let cases = [
        ("Hello World", "hello-world"),
        ("What's new?", "whats-new"),
        ("C++ & Rust", "c--rust"),
        ("Über café", "über-café"),
        ("日本語 の 見出し", "日本語-の-見出し"),
        ("Party 🎉 time", "party--time"),
        (
            "`code` and *emph* and **strong**",
            "code-and-emph-and-strong",
        ),
        ("snake_case_name", "snake_case_name"),
        ("Already-hyphenated", "already-hyphenated"),
        ("1. Intro", "1-intro"),
        ("Ελληνικά ΑΒΓ", "ελληνικά-αβγ"),
        ("cafe\u{301} au lait", "cafe\u{301}-au-lait"),
        ("a &amp; b", "a--b"),
        ("!!!", ""),
    ];
    for (heading, slug) in cases {
        assert_eq!(slugs(&format!("# {heading}\n")), [slug], "{heading:?}");
    }
}

#[test]
fn duplicate_headings_get_numeric_suffixes_in_order() {
    assert_eq!(
        slugs("# Foo\n\n# Foo\n\n# Foo\n"),
        ["foo", "foo-1", "foo-2"]
    );
}

#[test]
fn a_generated_slug_never_collides_with_a_literal_one() {
    assert_eq!(
        slugs("# foo\n# foo\n# foo-1\n"),
        ["foo", "foo-1", "foo-1-1"]
    );
    assert_eq!(slugs("# foo-1\n# foo\n# foo\n"), ["foo-1", "foo", "foo-2"]);
}

#[test]
fn the_fixture_outline_is_exact() {
    let got: Vec<String> = outline(&fixture())
        .into_iter()
        .map(|h| format!("{} {}", h.level, h.slug))
        .collect();
    assert_eq!(
        got,
        [
            "1 outline-fixture",
            "2 hello-world",
            "3 whats-new",
            "2 c--rust",
            "2 über-café",
            "2 日本語-の-見出し",
            "2 party--time",
            "2 code-and-emph-and-strong",
            "2 snake_case_name",
            "2 already-hyphenated",
            "2 1-intro",
            "2 foo",
            "2 foo-1",
            "2 setext-heading",
            "2 quoted-heading",
            "2 listed-heading",
            "2 foo-2",
            "2 foo-1-1",
            "2 foo-3",
            "1 top-setext",
        ]
    );
}

#[test]
fn pos_is_the_source_start_of_the_heading_block() {
    let doc = fixture();
    let text = doc.text.text();
    let hs: Vec<Heading> = outline(&doc);
    assert_eq!(hs.len(), 20);
    for h in &hs {
        let rest = &text[h.pos.offset..];
        let line = rest.lines().next().unwrap();
        let atx = line.starts_with('#');
        let setext = h.text == line;
        assert!(atx || setext, "{h:?} at {line:?}");
        assert_eq!(h.pos.line, text[..h.pos.offset].matches('\n').count() + 1);
    }
    // Setext: the text line, not the underline; in a quote: the `#`.
    let setext = hs.iter().find(|h| h.slug == "setext-heading").unwrap();
    assert!(text[setext.pos.offset..].starts_with("Setext heading\n"));
    let quoted = hs.iter().find(|h| h.slug == "quoted-heading").unwrap();
    assert!(text[quoted.pos.offset..].starts_with("## Quoted heading"));
}

#[test]
fn an_image_in_a_heading_is_its_alt_text() {
    let hs = outline(&parse_str(
        "# A ![b *c* `d` [e](u)](y) f\n\nA ![b\nc](y)\n---\n",
    ));
    let got: Vec<(&str, &str)> = hs
        .iter()
        .map(|h| (h.text.as_str(), h.slug.as_str()))
        .collect();
    assert_eq!(got, [("A b c d e f", "a-b-c-d-e-f"), ("A b\nc", "a-bc")]);
}

/// The outline, and with it the slug and the breadcrumbs, is of the alt text
/// alone, not of what says in the document that an image is there.
#[test]
fn an_image_without_alt_text_or_within_a_link_adds_no_words_to_a_heading() {
    let hs = outline(&parse_str("# A ![](i.png) b [![c](i.png)](u.md)\n"));
    let got: Vec<(&str, &str)> = hs
        .iter()
        .map(|h| (h.text.as_str(), h.slug.as_str()))
        .collect();
    assert_eq!(got, [("A  b c", "a--b-c")]);
}
