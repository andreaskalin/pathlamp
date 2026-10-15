//! Keeping the place across a reload: finding a position of an old
//! revision of a document again in the new one.

use codeless_model::{Anchor, Location};
use codeless_text::TextStore;

/// A heading as re-anchoring sees it: its slug and the byte offset it
/// starts at. The caller supplies them in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub slug: String,
    pub offset: usize,
}

/// Which stage found the place again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Exact,
    Snippet,
    Heading,
    Line,
}

pub fn anchor_of(_old: &TextStore, _headings: &[Heading], _offset: usize) -> Anchor {
    todo!()
}

pub fn re_anchor(
    _old: &TextStore,
    _new: &TextStore,
    _old_headings: &[Heading],
    _new_headings: &[Heading],
    _offset: usize,
) -> (usize, Stage) {
    todo!()
}

pub fn re_anchor_location(
    _old: &TextStore,
    _new: &TextStore,
    _old_headings: &[Heading],
    _new_headings: &[Heading],
    _location: &Location,
) -> Location {
    todo!()
}
