//! Paragraphs: their inline spans, one line per break.
//!
//! Lines are broken only at `break` spans; wrapping at the layout width
//! is the `wrapping` story's, layered on these lines. A line's source
//! runs from the paragraph's start, or the end of the break before it,
//! to the start of the break after it, or the paragraph's end.

use crate::builder::Builder;
use crate::inline;
use codeless_model::Block;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    b.begin(&block.id, block.source.start.offset);
    inline::spans(b, text, &block.spans);
    b.end(block.source.end.offset);
}
