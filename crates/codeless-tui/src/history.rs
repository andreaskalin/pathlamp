//! The history pane: the entries of `nav.history`, one row each, the
//! current entry marked, with a cursor of the client's own
//! (`docs/decisions.md`, P29), moved with `pane.move` and picked with
//! `pane.pick`.
//!
//! The list is read when the pane opens and whenever the session's
//! generation changes while it is open ([`crate::view::follow`]), and
//! the cursor then starts on the current entry. After a pick the pane
//! stays open, as the directory pane does, and focus goes back to the
//! document.

use ratatui::buffer::Buffer;
use serde_json::Value;

use crate::style::{cell_style, overlaid};
use crate::view::ViewState;

/// The pane's name.
pub(crate) const NAME: &str = "history";

/// One history entry as the pane lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    /// The last component of the entry's path.
    name: String,
    /// The entry's cursor line, from 1.
    line: u64,
}

/// What the pane lists and where its cursor is.
#[derive(Debug, Default)]
pub(crate) struct History {
    rows: Vec<Row>,
    /// The entry the session is at.
    current: usize,
    cursor: usize,
}

impl History {
    /// Takes a `nav.history` result; with none (the command failed) the
    /// list is empty. The cursor goes to the current entry.
    pub(crate) fn load(&mut self, list: Option<&Value>) {
        self.rows = list
            .and_then(|l| l["entries"].as_array())
            .map(|entries| {
                entries
                    .iter()
                    .map(|entry| {
                        let path = entry["location"]["path"].as_str().unwrap_or_default();
                        Row {
                            name: path
                                .rsplit('/')
                                .find(|c| !c.is_empty())
                                .unwrap_or(path)
                                .into(),
                            line: entry["location"]["pos"]["line"].as_u64().unwrap_or(1),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.current = list
            .and_then(|l| l["index"].as_u64())
            .and_then(|i| usize::try_from(i).ok())
            .unwrap_or(0)
            .min(self.rows.len().saturating_sub(1));
        self.cursor = self.current;
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    /// Puts the cursor on entry `index`, or the nearest one that exists;
    /// returns where it is.
    pub(crate) fn set_cursor(&mut self, index: usize) -> usize {
        self.cursor = index.min(self.rows.len().saturating_sub(1));
        self.cursor
    }
}

/// Draws the rows into the body of a pane `width` columns wide (the last
/// is the divider) starting at column `x`, on the rows `1..rows`: a
/// marker column (`*` on the current entry), the file name and the
/// line; the cursor's row in the `cursor.line` overlay.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, x: u16, width: u16, rows: u16) {
    let room = usize::from(width.saturating_sub(1));
    let body = usize::from(rows.saturating_sub(1));
    if room == 0 || body == 0 {
        return;
    }
    let history = &view.history;
    let first = history
        .cursor
        .saturating_sub(body / 2)
        .min(history.rows.len().saturating_sub(body));
    let plain = view.theme.resolve("text");
    let overlay = view.theme.resolve("cursor.line");
    for (y, (index, row)) in (1..rows).zip(history.rows.iter().enumerate().skip(first)) {
        let style = if index == history.cursor {
            overlaid(plain, &overlay)
        } else {
            plain
        };
        let style = cell_style(&style);
        let name: String = row
            .name
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let mark = if index == history.current { '*' } else { ' ' };
        buffer.set_string(x, y, " ".repeat(room), style);
        buffer.set_stringn(x, y, format!("{mark}{name}:{}", row.line), room, style);
    }
}
