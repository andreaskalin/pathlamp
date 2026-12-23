//! The alt text of an image whose pieces cannot be placed is one text with
//! the source of the image. An entity as long as the character it stands
//! for (`&nGt;`) is taken for that character further on, which leaves no
//! source for the piece after it (release 2, inline-places-parser).

use pathlamp_markdown::parse;
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::TextStore;

const IMAGE: &str = "![&nGt;*a*\u{226b}\u{20d2}](u)";

fn check(image: &Span) {
    assert_eq!(image.kind, SpanKind::Image);
    let [alt] = image.children.as_slice() else {
        panic!("one piece: {image:?}");
    };
    assert_eq!(alt.kind, SpanKind::Text);
    assert_eq!(alt.text, "\u{226b}\u{20d2}a\u{226b}\u{20d2}");
    assert_eq!(alt.source, image.source);
}

#[test]
fn an_alt_text_without_places_in_a_paragraph_is_one_text() {
    let doc = parse("t.md", TextStore::from_bytes(IMAGE.as_bytes()));
    check(&doc.blocks[0].spans[0]);
}

#[test]
fn an_alt_text_without_places_in_a_cell_is_one_text() {
    let md = format!("| h |\n|---|\n| {IMAGE} |\n");
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    check(&doc.blocks[0].rows[1][0][0]);
}
