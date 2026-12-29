//! A link round an image is what the author offers to follow: all of the
//! image is that link's, not that of its own file.

mod common;

use common::doc;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_model::{Span, SpanKind};

/// The id of the first link span, which is not an image.
fn link_id(spans: &[Span]) -> Option<String> {
    spans.iter().find_map(|span| match &span.link {
        Some(link) if span.kind == SpanKind::Link => Some(link.id.clone()),
        _ => link_id(&span.children),
    })
}

/// Checks that all that `md`, a paragraph, shows of its images is the
/// link round it, at every width.
fn all_of_the_outer_link(md: &str) {
    let document = doc(md);
    let outer = link_id(&document.blocks[0].spans).expect("a link");
    for columns in 1..=30 {
        let l = layout(
            &document,
            columns,
            &LayoutOptions::default(),
            Glyphs::Unicode,
        );
        let links: Vec<Option<&str>> = l
            .lines
            .iter()
            .flat_map(|line| &line.runs)
            .filter(|run| run.class == "image")
            .map(|run| run.link.as_deref())
            .collect();
        assert!(!links.is_empty(), "{md:?}");
        assert!(
            links.iter().all(|link| *link == Some(outer.as_str())),
            "{md:?} at {columns}: {links:?}, not {outer}"
        );
    }
}

#[test]
fn a_linked_image() {
    all_of_the_outer_link("[![a b](i.png)](u.md)");
}

#[test]
fn a_linked_image_without_alt_text() {
    all_of_the_outer_link("[![](i.png)](u.md)");
}

#[test]
fn a_linked_reference_image() {
    all_of_the_outer_link("[![a][r]][s]\n\n[r]: i.png\n[s]: u.md");
}

#[test]
fn an_image_among_the_text_of_a_link() {
    all_of_the_outer_link("[see ![a](i.png) now](u.md)");
}

#[test]
fn a_linked_image_in_emphasis() {
    all_of_the_outer_link("*[![a](i.png)](u.md)*");
}
