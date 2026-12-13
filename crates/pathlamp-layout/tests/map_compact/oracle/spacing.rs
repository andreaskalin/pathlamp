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
//! A blank line is a [`Line`](crate::oracle::Line) with no runs. It maps to no
//! source, and its `block` is the id of the block it precedes: the blank
//! lines above a block belong to it, so laying out a subset of top-level
//! blocks gives the same lines as the full layout. Its `source` is an
//! empty range at the start of the source line it stands for: the k-th
//! blank line of a gap stands for the k-th source line after the
//! preceding block, while that line is above the following block, and
//! for the following block's start otherwise. So the status line counts
//! a blank source line as itself, not as the line below it.

use crate::oracle::builder::Builder;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::{PosSpec, TextStore};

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

/// Add `count` blank lines between `previous` and `next` that belong to
/// `owner`. Between lines only.
pub(crate) fn blank_lines(
    b: &mut Builder<'_>,
    owner: &str,
    previous: Option<&Block>,
    next: &Block,
    count: usize,
) {
    let after = previous.map(|p| p.source.end.offset);
    for k in 0..count {
        let at = blank_offset(b.text(), after, next.source.start.offset, k);
        b.blank(owner, at);
    }
}

/// The offset the `k`-th blank line between a block ending at `after`
/// and one starting at `before` stands for.
fn blank_offset(text: &TextStore, after: Option<usize>, before: usize, k: usize) -> usize {
    let (Some(after), Ok(next)) = (after, text.offset_to_pos(before)) else {
        return before;
    };
    let Ok(end) = text.offset_to_pos(after) else {
        return before;
    };
    // An end at the start of a line is the end of the line above.
    let last = if end.col == 1 && end.line > 1 {
        end.line - 1
    } else {
        end.line
    };
    let line = last + 1 + k;
    if line >= next.line {
        return before;
    }
    text.pos_to_offset(&PosSpec::at_line_col(line, 1))
        .unwrap_or(before)
}
