//! The room of a picture: what a block with a picture in
//! [`drawings`](crate::LayoutOptions::drawings) is laid out as.
//!
//! As many rows as the picture has, each as wide as it and [`EDGES`], the
//! blank column at each side. They are blanks, with what the containers put
//! before a block's rows and nothing else: no frame, no fence, no gutter, and
//! no wrapping where the picture is wider than the layout. What tells such a
//! line from any other is its [`picture`](crate::Line::picture), not its text.
//! The source of every row is the whole block, its marks included, and the
//! row's one unit maps to it, the blank columns too: no cell of a picture is
//! from one character of the source.

use crate::builder::Builder;
use crate::map::Unit;
use crate::{DrawnId, PictureSize, Run};
use pathlamp_model::{Block, BlockKind};

/// The blank columns beside a picture, one at each side.
const EDGES: usize = 2;

/// Lays `block` out as the room of a picture of `size`.
pub(crate) fn lay_out(b: &mut Builder<'_>, block: &Block, size: PictureSize) {
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let class = match block.kind {
        BlockKind::Math { .. } => "math.block",
        BlockKind::Code { .. } => "code.block",
        _ => "text",
    };
    let of = DrawnId::from(block.id.as_str());
    let cells = usize::from(size.cols) + EDGES;
    for row in 0..usize::from(size.rows) {
        let blanks = Run {
            text: " ".repeat(cells),
            class: class.to_string(),
            link: None,
            style: None,
        };
        let unit = Unit::single(0, cells, Some(start..end));
        b.picture_line(&of, row, blanks, unit, (start, end));
    }
}

/// The columns a picture may have in what is laid out next, without a row
/// wider than the layout: one at least.
pub(crate) fn room(b: &Builder<'_>) -> usize {
    let width = b.width().saturating_sub(b.context_width());
    width.saturating_sub(EDGES).max(1)
}
