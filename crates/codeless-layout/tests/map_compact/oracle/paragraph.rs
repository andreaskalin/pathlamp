//! Paragraphs: their inline spans, wrapped at the layout width.
//!
//! Lines are broken at hard `break` spans and, greedily, at the width
//! (see the `wrap` module). A soft break is a space whose source is the
//! line ending, so the paragraph rewraps to the width; with
//! `join_lines` off it breaks the line as a hard one does. A line's
//! source runs from the paragraph's start, or the end of the break
//! before it, or the start of its first unit, to the start of the break
//! after it, the start of the next line's first unit, or the
//! paragraph's end. Whitespace dropped at a wrap belongs to
//! the source of the line it ends.

use crate::oracle::builder::{Builder, Prefix};
use crate::oracle::inline;
use codeless_model::Block;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    lay_out_prefixed(b, text, block, &[], &[]);
}

/// Lay out the paragraph with `first` at the start of its first line and
/// `next` at the start of every other (the hanging indent of a list item,
/// the bar of a quote).
pub(crate) fn lay_out_prefixed(
    b: &mut Builder<'_>,
    text: &str,
    block: &Block,
    first: &[Prefix],
    next: &[Prefix],
) {
    b.set_wrap(first, next);
    b.begin(&block.id, block.source.start.offset);
    inline::spans(b, text, &block.spans);
    b.end(block.source.end.offset);
    b.clear_wrap();
}
