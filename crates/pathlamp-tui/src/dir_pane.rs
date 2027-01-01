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
//!   current dispatches `nav.goto` back to the area's file at the place
//!   the session left in it, then `nav.update` with its top line: a jump
//!   too, so `nav.back`
//!   re-enters the listing. Never `doc.open`. The area stays on the
//!   place it stands on ([`crate::away`]).
//! * **Following.** A directory made current while the area shows a
//!   file focuses the pane; a file made current while it has focus
//!   returns focus to the document ([`follow_focus`]).
//! * **No file.** Started on a directory, the area shows it until the
//!   pane takes focus; the area is then empty, focusing the document is
//!   error 1002, and closing the pane gives the area the directory back.
//!
//! An open pane without focus shows the last listing it showed.

use std::path::Path;

use pathlamp_core::Document;
use pathlamp_core::check_untyped;
use pathlamp_core::command::{Context, Error};
use pathlamp_layout::Glyphs;
use pathlamp_text::{WidthOptions, cut_middle};
use ratatui::buffer::Buffer;
use serde_json::json;

use crate::away::Return;
use crate::pane_rows::{self, Fold, Look, Row};
use crate::view::ViewState;

/// The pane's name.
pub(crate) const NAME: &str = "dir";

/// The column a name starts at before its level's indent: the marker
/// column and the two of the fold glyph.
pub(crate) const NAME_COLUMN: u16 = 3;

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
/// current again at the place left and its top line, or, with no file in the
/// area, the directory goes back to the area. So it does when the file
/// cannot be opened again; an open pane has the focus again then
/// ([`follow_focus`]).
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
    let list = context.dispatch("nav.history", json!({}))?;
    let way = context.state_mut().way_back(position, &list);
    if let Err(error) = go_back(context, &path, &way) {
        context.state_mut().refollow();
        return Err(error);
    }
    let list = context.dispatch("nav.history", json!({}))?;
    let mut info = context.dispatch("session.info", json!({}))?;
    let index = list["index"].as_u64().unwrap_or(0);
    let state = context.state_mut();
    state.went_back(&way, index, info["location"].take());
    Ok(())
}

/// Goes back to the file at `path` by `way`. One that was closed is opened
/// here and may have changed: its line holds, and the column if the line has
/// it. With fewer lines it is the last, where the history has the place left
/// now.
fn go_back(context: &mut Context<'_, ViewState>, path: &str, way: &Return) -> Result<(), Error> {
    check_untyped(context.registry_mut(), path)?;
    let line = way.told.line;
    let there = context.dispatch("nav.goto", json!({ "path": path, "line": line }));
    if there.is_ok() {
        context.dispatch("nav.update", way.told.params())?;
        if let Some(col) = way.col {
            let _ = context.dispatch("nav.update", json!({ "line": line, "col": col }));
        }
        return Ok(());
    }
    context.dispatch("nav.goto", json!({ "path": path }))?;
    let list = context.dispatch("nav.history", json!({}))?;
    let now = list["index"].as_u64().unwrap_or(0);
    let before = list["entries"].as_array().into_iter().flatten();
    let before = before.take_while(|entry| entry["index"].as_u64() < Some(now));
    let left = before.filter(|entry| entry["location"]["path"] == path);
    if let Some(left) = left.last() {
        let line = &left["location"]["pos"]["line"];
        context.dispatch("nav.update", json!({ "line": line }))?;
    }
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
/// already, off it for a file. Called by [`crate::view::follow`] once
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

/// What the pane draws of one entry of the listing, from the entry's
/// `line` block: what the layout does not keep of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    /// How many levels down the entry is.
    pub(crate) depth: usize,
    /// `Some(open)` for a folder, `None` for anything else.
    pub(crate) folder: Option<bool>,
    /// The message of an entry that could not be read or listed.
    pub(crate) error: Option<String>,
    /// The entry's path as the listing links to it: absolute.
    pub(crate) path: Option<std::path::PathBuf>,
}

/// The source line, from 1, of the entry at `path` in the directory document
/// `listing`; `None` when it does not list it.
pub(crate) fn line_of(listing: &Document, path: &Path) -> Option<usize> {
    let mut stack: Vec<_> = listing.blocks.iter().collect();
    while let Some(block) = stack.pop() {
        let mut links = block.spans.iter().filter_map(|span| span.link.as_ref());
        if links
            .next()
            .is_some_and(|link| Path::new(&link.target) == path)
        {
            return Some(block.source.start.line);
        }
        stack.extend(block.children.iter());
    }
    None
}

/// Draws the directory pane's view into the body of a pane `width`
/// columns wide (the last is the divider) starting at column `x`, on the
/// rows `1..rows`, as the toc is drawn ([`pane_rows`]): the listing from
/// its top line, one row to a layout line, a marker for the cursor's
/// row, two columns of indent a level, the fold glyph of a folder (two
/// blanks for any other entry), the name in the class the layout gave
/// it (`dir.*`), cut in the middle when it is wider than the room, and
/// an unreadable entry's message dim after two spaces. While the
/// directory wraps (`view.wrap`), a name is drawn whole instead: its
/// first row as the entry, the others hanging under the name, with no
/// marker and no fold glyph, and the cursor's overlay on all of them.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, x: u16, width: u16, rows: u16) {
    let room = usize::from(width.saturating_sub(1));
    let body = usize::from(rows.saturating_sub(1));
    if room == 0 || body == 0 {
        return;
    }
    let shown = view.dir();
    let plain = view.theme.resolve("text");
    let dim = view.theme.resolve("dir.hidden");
    let mark = match view.glyphs {
        Glyphs::Unicode | Glyphs::Basic => "…",
        Glyphs::Ascii => "..",
    };
    let lines = &shown.layout.lines;
    let wrapped = shown.wraps_lines();
    let cursor_block = lines.get(shown.cursor).map(|line| &line.block);
    let list: Vec<Row> = (shown.top..lines.len())
        .take(body)
        .map(|index| {
            let line = &lines[index];
            let first = index == 0 || lines[index - 1].block != line.block;
            let on = if wrapped {
                cursor_block == Some(&line.block)
            } else {
                index == shown.cursor
            };
            let marker = if on && first { '>' } else { ' ' };
            let blank = Row {
                marker,
                depth: 0,
                fold: Fold::None,
                runs: Vec::new(),
                on,
            };
            let Some(item) = shown.entries.get(&line.block).filter(|_| first || wrapped) else {
                return blank;
            };
            let mut named = line.runs.iter().filter(|run| run.link.is_some());
            let Some(class) = named.next().map(|run| run.class.clone()) else {
                return blank;
            };
            let name: String = line
                .runs
                .iter()
                .filter(|run| run.link.is_some())
                .map(|run| run.text.as_str())
                .collect();
            let style = view.theme.resolve_run(&class, true);
            let lead = usize::from(NAME_COLUMN) + 2 * item.depth;
            let name = if wrapped {
                name
            } else {
                cut_middle(
                    &name,
                    room.saturating_sub(lead),
                    mark,
                    WidthOptions::default(),
                )
            };
            let mut runs = vec![(name, style)];
            if let Some(message) = item.error.as_ref().filter(|_| first) {
                runs.push((format!("  {message}"), dim));
            }
            Row {
                marker,
                depth: item.depth,
                fold: match item.folder.filter(|_| first) {
                    None => Fold::None,
                    Some(true) => Fold::Open,
                    Some(false) => Fold::Closed,
                },
                runs,
                on,
            }
        })
        .collect();
    // Reversed only while `enter` acts on the pane's row: without the focus
    // it acts on the document's.
    let cursor = if view.dir_shown() {
        "cursor.entry"
    } else {
        "cursor.line"
    };
    let look = Look {
        glyphs: view.glyphs,
        folds: true,
        plain,
        overlay: view.theme.resolve(cursor),
        ellipsis: true,
    };
    pane_rows::draw(buffer, x, width, rows, &list, &look);
}
