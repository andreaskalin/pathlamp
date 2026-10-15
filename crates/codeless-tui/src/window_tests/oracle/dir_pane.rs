//! The directory pane: where the client draws the session's current
//! document while it is a directory (`docs/decisions.md`, P29).
//!
//! **The directory is current exactly while the pane has focus.** The
//! pane has no selection of its own: its cursor is the session's, moved
//! with `view.*` like the document's, and the `dir.*` commands act on
//! it. The document area keeps showing the last file meanwhile.
//!
//! * **Entering.** Focus moving to the pane while a file is current
//!   dispatches `dir.up`, which opens the file's directory with the
//!   cursor on the file: a jump.
//! * **Leaving.** Focus moving off the pane while the directory is
//!   current dispatches `nav.goto` back to the area's file at its line,
//!   then `nav.update` with its top line: a jump too, so `nav.back`
//!   re-enters the listing. Never `doc.open`.
//! * **Following.** A directory made current while the area shows a
//!   file focuses the pane; a file made current while it has focus
//!   returns focus to the document ([`follow_focus`]).
//! * **No file.** Started on a directory, the area shows it until the
//!   pane takes focus; the area is then empty, focusing the document is
//!   error 1002, and closing the pane gives the area the directory back.
//!
//! An open pane without focus shows the last listing it showed.

use codeless_core::command::{Context, Error};
use ratatui::buffer::Buffer;
use serde_json::json;

use crate::window_tests::oracle::style::{cell_style, overlaid};
use crate::window_tests::oracle::view::ViewState;

/// The pane's name.
pub(crate) const NAME: &str = "dir";

/// What follows focus moving onto the pane: the file's directory is
/// made current (`dir.up`), or, when a directory is current already,
/// the area hands it to the pane.
pub(crate) fn enter(context: &mut Context<'_, ViewState>) {
    let view = context.state_mut();
    if view.dir_current() {
        view.clear_area();
    } else if view.area().id().is_some() {
        // A file `dir.up` cannot leave (one with no parent directory)
        // leaves the pane empty; focusing it is not undone.
        let _ = context.dispatch("dir.up", json!({}));
    }
}

/// What follows focus moving off the pane: the area's file is made
/// current again at its line and top line, or, with no file in the
/// area, the directory goes back to the area.
///
/// # Errors
///
/// What `nav.goto` or `nav.update` fail with.
pub(crate) fn leave(context: &mut Context<'_, ViewState>) -> Result<(), Error> {
    let view = context.state_mut();
    if !view.dir_current() {
        return Ok(());
    }
    let Some((path, position)) = view.area_file() else {
        view.refollow();
        return Ok(());
    };
    context.dispatch("nav.goto", json!({ "path": path, "line": position.line }))?;
    context.dispatch("nav.update", position.params())?;
    Ok(())
}

/// Error 1002 when focus may not move to the document: the pane shows
/// the current directory and the area has no file to go back to.
pub(crate) fn check_leave_to_document(view: &ViewState) -> Result<(), Error> {
    if view.dir_current() && view.panes.is_focused(NAME) && view.area_file().is_none() {
        return Err(Error::nothing_to_do(
            "pane.no_document",
            "there is no file to go back to: close the directory pane instead",
        ));
    }
    Ok(())
}

/// Moves focus with the session's current document `id` while the pane
/// is open: onto the pane for a directory the area does not show
/// already, off it for a file. Called by [`crate::window_tests::oracle::view::follow`] once
/// it knows whether the document is a directory.
pub(crate) fn follow_focus(view: &mut ViewState, id: &str) {
    if !view.panes.is_open(NAME) {
        return;
    }
    let focused = view.panes.is_focused(NAME);
    if view.dir_current() && !focused && view.area().id().is_some_and(|shown| shown != id) {
        view.panes.set_focus(Some(NAME));
    } else if !view.dir_current() && focused {
        view.panes.set_focus(None);
    }
}

/// Draws the directory pane's view into the body of a pane `width`
/// columns wide (the last is the divider) starting at column `x`, on the
/// rows `1..rows`: the listing from its top line, each run in its
/// class's style, the cursor's row in the `cursor.line` overlay.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, x: u16, width: u16, rows: u16) {
    let room = usize::from(width.saturating_sub(1));
    if room == 0 {
        return;
    }
    let shown = view.dir();
    let overlay = view.theme.resolve("cursor.line");
    let plain = view.theme.resolve("text");
    let lines = shown.layout.lines.iter().enumerate().skip(shown.top);
    for (y, (index, line)) in (1..rows).zip(lines) {
        let on = index == shown.cursor;
        if on {
            buffer.set_string(
                x,
                y,
                " ".repeat(room),
                cell_style(&overlaid(plain, &overlay)),
            );
        }
        let mut column = x;
        for run in &line.runs {
            let left = room.saturating_sub(usize::from(column - x));
            if left == 0 {
                break;
            }
            let mut style = view.theme.resolve_run(&run.class, run.link.is_some());
            if on {
                style = overlaid(style, &overlay);
            }
            (column, _) = buffer.set_stringn(column, y, &run.text, left, cell_style(&style));
        }
    }
}
