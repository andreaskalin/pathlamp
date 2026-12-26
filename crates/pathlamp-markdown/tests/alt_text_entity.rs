//! The pieces of an image's alt text have their own sources, also where an
//! entity as long as the characters it stands for (`&nGt;`) comes before
//! those same characters (release 2, inline-places-parser).

use pathlamp_markdown::parse;
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::TextStore;

const IMAGE: &str = "![&nGt;*a*\u{226b}\u{20d2}](u)";

/// `image` is [`IMAGE`] in `md`.
fn check(md: &str, image: &Span) {
    assert_eq!(image.kind, SpanKind::Image);
    let source = |span: &Span| &md[span.source.start.offset..span.source.end.offset];
    assert_eq!(source(image), IMAGE);
    let pieces: Vec<_> = image
        .children
        .iter()
        .map(|piece| (piece.kind, piece.text.as_str(), source(piece)))
        .collect();
    let both = "\u{226b}\u{20d2}";
    assert_eq!(
        pieces,
        [
            (SpanKind::Text, both, "&nGt;"),
            (SpanKind::Text, "a", "a"),
            (SpanKind::Text, both, both),
        ]
    );
}

#[test]
fn an_entity_and_its_characters_in_an_alt_text_in_a_paragraph() {
    let doc = parse("t.md", TextStore::from_bytes(IMAGE.as_bytes()));
    check(IMAGE, &doc.blocks[0].spans[0]);
}

#[test]
fn an_entity_and_its_characters_in_an_alt_text_in_a_cell() {
    let md = format!("| h |\n|---|\n| {IMAGE} |\n");
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    check(&md, &doc.blocks[0].rows[1][0][0]);
}
