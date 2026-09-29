//! Blank lines between blocks.
//!
//! One rule, defined here for every block, after markless (two blank
//! lines above a heading, one below):
//!
//! * **Top level.** The gap between two top-level blocks is decided by
//!   the block that follows: two blank lines above a heading, one above
//!   any other block. So a heading has two blank lines above it and, as
//!   the next block is not a heading, one below; a heading followed by a
//!   heading has two between them. The first block of the document has
//!   none above it, and nothing follows the last block.
//! * **Nested.** Blocks inside a container (list item, quote, alert,
//!   footnote) are separated by [`nested_blank_lines`] blank lines,
//!   whatever their kind. A container story that lays out its children
//!   calls it between siblings (none before the first child), and decides
//!   itself where the rule does not apply (the items of a tight list).
//!
//! A blank line is a [`Line`](crate::Line) with no runs. It maps to no
//! source, its `source` is the empty range at the start of the block it
//! precedes, and its `block` is that block's id: the blank lines above a
//! block belong to it, so laying out a subset of top-level blocks gives
//! the same lines as the full layout.

use crate::builder::Builder;
use codeless_model::{Block, BlockKind};

/// Blank lines above the top-level block of `kind` at document position
/// `index` (0 for the first block). The `line` blocks of a text document
/// follow each other directly; a blank source line is its own block.
pub fn blank_lines_above(kind: &BlockKind, index: usize) -> usize {
    match kind {
        _ if index == 0 => 0,
        BlockKind::Line => 0,
        BlockKind::Heading { .. } => 2,
        _ => 1,
    }
}

/// Blank lines between sibling blocks inside a container.
pub fn nested_blank_lines() -> usize {
    1
}

/// Add `count` blank lines that belong to `block`. Between lines only.
pub(crate) fn blank_lines(b: &mut Builder<'_>, block: &Block, count: usize) {
    let at = block.source.start.offset;
    for _ in 0..count {
        b.blank(&block.id, at);
    }
}
