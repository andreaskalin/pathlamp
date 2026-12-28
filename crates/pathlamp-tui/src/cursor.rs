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
//!
//! `col` places the column cursor ([`crate::column`]) on a character of
//! the line and turns it on; that is a motion of the column cursor, so
//! the viewport scrolls only if the character's row is outside it, and
//! then until it is on the nearest edge: the margin is the pager's.
//! While the column cursor is on, the result
//! also has its `col` and `offset`, and `line` is the source line the
//! cursor's character is on: a layout line may show several source
//! lines joined, and the column is counted on one.

use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct CursorParams {
    /// The source line, from 1, to make current; a line outside the
    /// document is the nearest one inside it. Omitted: only reports.
    line: Option<i64>,
    /// The column, from 1, in characters of the source line: places the
    /// column cursor and turns it on.
    col: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
struct CursorResult {
    /// The source line, from 1, that the cursor's layout line starts on;
    /// with the column cursor on, the one its character is on.
    line: usize,
    /// The cursor's layout line, counted from 0.
    index: usize,
    /// The column cursor's column on `line`, from 1, in characters;
    /// only while the column cursor is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    col: Option<usize>,
    /// The column cursor's offset in bytes from the start of the text;
    /// only while the column cursor is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<usize>,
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
             reports it without `line`. `col` (from 1, in characters of \
             the source line; of the current line without `line`) places \
             the column cursor on that character and turns it on: a \
             character that is not drawn (markup, or past the end of the \
             line) is the nearest drawn one, and the viewport scrolls \
             only when its row is outside it. Returns the source line and \
             the layout line (from 0), and while the column cursor is on \
             (`view.column`) its `col` and its `offset` in bytes of the \
             text. Error 1006 (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: CursorParams| {
            let rows = view.active_rows()?;
            let from_one = |value: i64| usize::try_from(value.max(1)).unwrap_or(usize::MAX);
            if p.line.is_some() || p.col.is_some() {
                let shown = view.active_mut();
                shown.held = None;
                let line = p.line.map_or_else(
                    || shown.current_line(),
                    |line| from_one(line).min(shown.source_lines.max(1)),
                );
                match p.col {
                    Some(col) => {
                        let top = shown.global_top();
                        shown.place_column(line, from_one(col));
                        let cursor = shown.global_cursor();
                        shown.reveal_at(top, cursor, rows, 0);
                    }
                    None => {
                        let top = shown.global_top();
                        let cursor = shown.locate_revealed(line);
                        shown.place_at_start_of(line);
                        let margin = view.effective_margin(rows);
                        let shown = view.active_mut();
                        shown.reveal_at(top, cursor, rows, margin);
                        shown.place_on_named(line);
                    }
                }
                view.tell_beside_blank(line);
            }
            let shown = view.active();
            let place = shown.column_place();
            Ok::<_, Error>(CursorResult {
                line: shown.current_line(),
                index: shown.global_cursor(),
                col: place.map(|place| place.col),
                offset: place.map(|place| place.offset),
            })
        },
    )
}
