//! Link records for the link-carrying inline nodes.
//!
//! comrak reports every link, reference link and autolink (angle or bare)
//! as one `Link` node. comrak 1.4 gives a reference link its label, but does
//! not tell an inline link from an autolink. All kinds are read from the
//! node's source text (`raw`, its exact range):
//!
//! * starts with `[` and ends with `)`: `explicit`, `[text](url "t")`;
//! * starts with `[` and ends with `]`: `reference`, `[text][id]`,
//!   `[text][]` or the shortcut `[text]` (a shortcut or collapsed
//!   reference with no definition is not a link node at all);
//! * anything else, `<url>`, `www.x.y` or `https://x.y`: `autolink`.
//!
//! Ids are left empty; [`pathlamp_model::Document::new`] assigns them.

use pathlamp_model::{Link, LinkKind};

/// The record of a comrak link node with source `raw`.
pub(crate) fn link(raw: &str, url: &str, title: &str) -> Link {
    let kind = if raw.starts_with('[') {
        if raw.ends_with(')') {
            LinkKind::Explicit
        } else {
            LinkKind::Reference
        }
    } else {
        LinkKind::Autolink
    };
    let mut link = Link::new(url, kind);
    if !title.is_empty() {
        link.title = Some(title.to_string());
    }
    link
}

/// The record of an inline image: kind `explicit`, the alt text as title.
pub(crate) fn image(src: &str, alt: &str) -> Link {
    let mut link = Link::new(src, LinkKind::Explicit);
    link.title = Some(alt.to_string());
    link
}

/// The record of a reference to the footnote `id`.
pub(crate) fn footnote(id: &str) -> Link {
    Link::new(id, LinkKind::Footnote)
}
