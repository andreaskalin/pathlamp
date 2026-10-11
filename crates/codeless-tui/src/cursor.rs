//! `view.cursor`: the current line.
//!
//! The cursor is a layout line of the view, separate from the top
//! line. `line` is a source line from 1, the same as for
//! `view.goto target=line`; the result says both the source line the
//! cursor's layout line starts on and the layout line itself, counted
//! from 0. Setting it scrolls the viewport just far enough to keep the
//! cursor `margin` lines from the top and the bottom of the document
//! rows (`ViewState::set_margin`, default 2), and no further than the
//! ends of the document.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::motion::first_layout_line;
use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct CursorParams {
    /// The source line, from 1, to make current; a line outside the
    /// document is the nearest one inside it. Omitted: only reports.
    line: Option<i64>,
    /// The column, from 1, in characters of the source line: places the
    /// column cursor and turns it on.
    #[allow(dead_code)]
    col: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
struct CursorResult {
    /// The source line, from 1, that the cursor's layout line starts on.
    line: usize,
    /// The cursor's layout line, counted from 0.
    index: usize,
}

/// Registers `view.cursor`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.cursor",
            Layer::View,
            Stability::Unstable,
            "Sets the current line to source line `line` (from 1; the \
             nearest line of the document when outside it) and scrolls the \
             viewport only as far as the scroll margin needs, or only \
             reports it without `line`. Returns the source line and the \
             layout line (from 0). Error 1006 (view.no_client) when no \
             client is attached.",
        ),
        |view: &mut ViewState, p: CursorParams| {
            let rows = view.active_rows()?;
            if let Some(line) = p.line {
                let line = usize::try_from(line.max(1)).unwrap_or(usize::MAX);
                let shown = view.active_mut();
                let line = line.min(shown.source_lines.max(1));
                shown.cursor = first_layout_line(&shown.layout, line);
                view.reveal_cursor(rows);
            }
            let shown = view.active();
            Ok::<_, Error>(CursorResult {
                line: shown.cursor_source_line().unwrap_or(1),
                index: shown.cursor,
            })
        },
    )
}
