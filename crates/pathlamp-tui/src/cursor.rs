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
//! `index` is a layout line, counted as the result counts it, and makes that
//! very one current: of a line that wraps into several rows any of them, where
//! `line` names the first. On the screen it scrolls nothing, whatever the
//! margin: it is what a click does, and what the reader points at stays where
//! it is. Elsewhere it scrolls as `line` does.
//!
//! `col` places the column cursor ([`crate::column`]) on a character of
//! the line and turns it on; that is a motion of the column cursor, so
//! the viewport scrolls only if the character's row is outside it, and
//! then until it is on the nearest edge: the margin is the pager's.
//! While the column cursor is on, the result
//! also has its `col` and `offset`, and `line` is the source line the
//! cursor's character is on: a layout line may show several source
//! lines joined, and the column is counted on one.
//!
//! The current line is drawn in the `cursor.line` overlay of the theme,
//! which is not seen on a row that draws no text ([`crate::view::DocView::empty_row`]):
//! there one cell is reversed, where the text would start ([`paint`]).
//!
//! In a directory listing the cursor's row has the `cursor.entry` overlay
//! (reverse) instead, as bold is not seen on a folder's name, which is
//! bold already ([`row_overlay`]). With a selection there the row is
//! underlined, beside the bold.

use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_theme::{Style, Underline};
use ratatui::buffer::Buffer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ends::Moved;
use crate::style::{cell_style, overlaid, theme_style};
use crate::view::ViewState;

#[derive(Deserialize, JsonSchema)]
struct CursorParams {
    /// The source line, from 1, to make current; a line outside the
    /// document is the nearest one inside it. Omitted: only reports.
    line: Option<i64>,
    /// The column, from 1, in characters of the source line: places the
    /// column cursor and turns it on.
    col: Option<i64>,
    /// The layout line, from 0 and as the result counts it, to make current;
    /// one past the end is the last. Not with `line` or `col`.
    index: Option<i64>,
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
             only when its row is outside it. `index` (from 0, as in the \
             result; the last one when past the end) makes that layout line \
             current: on the screen it scrolls nothing, elsewhere as far as \
             `line` does. Returns the source line and \
             the layout line (from 0), and while the column cursor is on \
             (`view.column`) its `col` and its `offset` in bytes of the \
             text. Error 1006 (view.no_client) when no client is attached, \
             error -32602 (view.cursor_params) for `index` with `line` or `col`.",
        ),
        |view: &mut ViewState, p: CursorParams| {
            let rows = view.active_rows()?;
            if p.index.is_some() || p.line.is_some() || p.col.is_some() {
                view.go_back_to_move();
                view.moved_on(Moved::ByCommand);
            }
            let from_one = |value: i64| usize::try_from(value.max(1)).unwrap_or(usize::MAX);
            if let Some(index) = p.index {
                if p.line.is_some() || p.col.is_some() {
                    return Err(Error::invalid_params(
                        "view.cursor_params",
                        "give either `index` or `line` and `col`",
                    ));
                }
                let margin = view.effective_margin(rows);
                let index = usize::try_from(index.max(0)).unwrap_or(usize::MAX);
                view.active_mut().stand_on_row(index, rows, margin);
            } else if p.line.is_some() || p.col.is_some() {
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
            Ok(view.at_place(|view| {
                let shown = view.active();
                let place = shown.column_place();
                CursorResult {
                    line: shown.current_line(),
                    index: shown.global_cursor(),
                    col: place.map(|place| place.col),
                    offset: place.map(|place| place.offset),
                }
            }))
        },
    )
}

/// Whether the cursor's row of the document is a listing's entry that
/// `enter` acts on, and nothing but the row shows it: no pane has the
/// focus, the cursor mode is off and a focused link is not elsewhere. Nor
/// is it after a scroll that left a selection behind, as long as that is
/// there: `enter` goes back to its end first. Nor while link hints are
/// shown: a label on the row could not be told from the name.
fn marks_entry(view: &ViewState) -> bool {
    let area = view.area();
    let left_behind = area.selected().is_some() && area.free_is_remembered();
    view.panes.focused_context().is_none()
        && !area.in_cursor_mode()
        && !left_behind
        && area.hints.is_none()
        && crate::link::follows_cursor_entry(view)
}

/// The overlay of the cursor's row of the document: everything that draws
/// that row takes it from here. One row of a listing at most is reversed,
/// the one `enter` acts on: `cursor.entry` is the row's only there. With a
/// selection, which is reversed itself, the row is underlined instead.
pub(crate) fn row_overlay(view: &ViewState) -> Style {
    let line = view.theme.resolve("cursor.line");
    if !marks_entry(view) {
        line
    } else if view.area().selected().is_some() {
        Style {
            underline: Underline::Single,
            ..line
        }
    } else {
        view.theme.resolve("cursor.entry")
    }
}

/// The layout line of a listing's entry that the cursor has reversed, where
/// what else reverses cells, as a search mark does, would not be seen.
pub(crate) fn reversed_entry(view: &ViewState) -> Option<usize> {
    let reversed = marks_entry(view) && row_overlay(view).reverse;
    view.area().cursor_line_drawn().filter(|_| reversed)
}

/// Draws the cursor line's cell on a row of the document that draws no text,
/// where the document starts at column `left`, `rows` rows from row 0. None
/// with something selected or in the cursor mode, which have cells of their
/// own, in the record view, on a row of a picture, or with a theme that
/// draws no cursor line.
pub(crate) fn paint(view: &ViewState, buffer: &mut Buffer, left: u16, rows: u16) {
    let area = view.area();
    let overlay = view.theme.resolve("cursor.line");
    let marked_otherwise =
        area.record_view().is_some() || area.in_cursor_mode() || area.selected().is_some();
    if marked_otherwise || overlay == Style::default() {
        return;
    }
    let blank = |line: &usize| {
        let picture = area.layout.lines.get(*line).map(|l| l.picture.is_some());
        area.empty_row(*line) && picture == Some(false)
    };
    let Some(line) = area.cursor_line_drawn().filter(blank) else {
        return;
    };
    // The row of an empty list item draws its marker where the text would be.
    let cell = area.empty_cell(buffer, left, rows, line);
    if let Some(cell) = cell.filter(|cell| cell.symbol() == " ") {
        let reverse = Style {
            reverse: true,
            ..overlay
        };
        cell.set_style(cell_style(&overlaid(theme_style(cell), &reverse)));
    }
}
