//! `view.hscroll`: scrolling over-wide lines sideways.
//!
//! The offset is the view's own, like the top line, in columns. It
//! only moves what the layout made wider than the document area: a
//! line that fits stays where it is, unless it is a row that ends early
//! in a table that is wider, and the frozen cells of a table (its first
//! column, `pathlamp_layout::FrozenRegion`) are drawn in place at every
//! offset ([`crate::view::render`]), unless the first column leaves the
//! others fewer than 8 columns: then it moves with them. It stops at 0 and at the last offset
//! that still shows something of the widest line, never in blank space.
//!
//! A source, text or results document that wraps its lines (`view.wrap`)
//! is scrolled as less scrolls a wrapping file: from an offset above 0
//! every line is chopped and shifted by that many columns, and back at
//! 0 the lines wrap again. The wrap state itself does not change.

use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct HscrollParams {
    /// Columns to move right, negative for left. Not with `offset`.
    count: Option<i64>,
    /// The offset to go to, from 0. Not with `count`.
    offset: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct HscrollResult {
    /// The horizontal offset now, in columns.
    offset: usize,
}

/// Registers `view.hscroll`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.hscroll",
            Layer::View,
            Stability::Unstable,
            "Scrolls the lines wider than the document area sideways: by \
             `count` columns (signed), or to `offset` (from 0), one of the \
             two. Stops at 0 and at the widest line's end. A table's first \
             column stays in place, unless it leaves fewer than 8 columns \
             for the others. In a source, text or results document that wraps \
             its lines, an offset above 0 shows every line chopped from that \
             column, and 0 wraps them again. Returns the new `offset`. Error 1006 \
             (view.no_client) when no client is attached, invalid \
             parameters when neither or both are given.",
        ),
        |view: &mut ViewState, p: HscrollParams| {
            view.client_size()?;
            let current = view.active().hscroll;
            let target = match (p.count, p.offset) {
                (Some(count), None) => {
                    let moved =
                        i128::try_from(current).expect("an offset fits") + i128::from(count);
                    usize::try_from(moved.max(0)).unwrap_or(usize::MAX)
                }
                (None, Some(offset)) => offset,
                _ => {
                    return Err(Error::invalid_params(
                        "view.hscroll_params",
                        "give either `count` or `offset`",
                    ));
                }
            };
            Ok(HscrollResult {
                offset: view.scroll_sideways(target),
            })
        },
    )
}
