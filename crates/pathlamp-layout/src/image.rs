//! Which images may have a picture: one alone on its line in a paragraph, or
//! all that a link there is of. Its line begins and ends with the paragraph or
//! a break, soft or hard, and has only blanks beside it. The picture has a room
//! ([`crate::picture`]). Any other image is shown as its text.
//!
//! This is the one place that decides, for the layout and for whoever has the
//! pictures made.

use std::ops::Range;

use pathlamp_model::{Block, BlockKind, Span, SpanKind};

use crate::DrawnId;
use crate::formula::{id_of, is_blank, spans_in};

/// An image that may have a picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Image<'a> {
    /// What a drawing of it is of.
    pub id: DrawnId,
    /// The image, or the link that it is all of.
    pub span: &'a Span,
    /// The file it names, as written.
    pub target: &'a str,
}

/// The images in the text of `block` that may have a picture, in order.
pub fn images_in(block: &Block) -> impl Iterator<Item = Image<'_>> {
    images_within(block, 0..usize::MAX)
}

/// Those of [`images_in`] that have a byte in `within`. It costs what the spans
/// there do.
pub fn images_within(block: &Block, within: Range<usize>) -> impl Iterator<Item = Image<'_>> {
    let spans = match block.kind {
        BlockKind::Paragraph => &block.spans[..],
        _ => &[],
    };
    spans_in(spans, within).filter_map(move |(nth, span)| {
        let target = target_alone(spans, nth)?;
        let id = id_of(block, span);
        Some(Image { id, span, target })
    })
}

/// The file that the span `nth` of a paragraph names, if it is an image that
/// may have a picture.
pub(crate) fn target_alone(spans: &[Span], nth: usize) -> Option<&str> {
    let target = target_of(&spans[nth])?;
    let is_end = |beside: Option<&Span>| beside.is_none_or(|s| s.kind == SpanKind::Break);
    let before = spans[..nth].iter().rev().find(|span| !is_blank(span));
    let after = spans[nth + 1..].iter().find(|span| !is_blank(span));
    (is_end(before) && is_end(after)).then_some(target)
}

/// The file of the image that `span` is, or that it is a link of and of
/// nothing else.
fn target_of(span: &Span) -> Option<&str> {
    match span.kind {
        SpanKind::Image => Some(&span.link.as_ref()?.target),
        SpanKind::Link => {
            let mut inner = span.children.iter().filter(|span| !is_blank(span));
            let image = inner.next().filter(|span| span.kind == SpanKind::Image)?;
            inner.next().is_none().then(|| target_of(image))?
        }
        _ => None,
    }
}
