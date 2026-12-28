//! The history pane: the entries of `nav.history`, one row each, the
//! current entry marked, with a cursor of the client's own
//! (`docs/decisions.md`, P29), moved with `pane.move` and picked with
//! `pane.pick`.
//!
//! The list is read when the pane opens and whenever the session's
//! generation changes while it is open ([`crate::view::follow`]), and
//! the cursor then starts on the current entry. A reload of a file not
//! shown moves the lines of its entries but not the generation: the
//! lines are read again then ([`crate::reload::refresh`]), the cursor
//! left where it is. The current entry's line is the cursor's, which moves
//! with neither: that row alone follows it ([`refresh`]). After a pick the
//! pane stays open, as the directory pane does, and focus goes back to the
//! document.

use pathlamp_core::Session;
use ratatui::buffer::Buffer;
use serde_json::Value;

use crate::pane_rows::{self, Fold, Look, Row as PaneRow};
use crate::view::{ViewState, view_state};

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
    /// The text `pane.filter` narrows the rows to; empty for none.
    filter: String,
    /// With a fuzzy filter, the indices `text.fuzzy` kept, in order;
    /// `None` for a substring filter.
    kept: Option<Vec<usize>>,
    /// Where the cursor was when the filter began.
    before: Option<usize>,
}

impl History {
    /// Takes a `nav.history` result; with none (the command failed) the
    /// list is empty. The cursor goes to the current entry.
    pub(crate) fn load(&mut self, list: Option<&Value>) {
        self.filter.clear();
        self.kept = None;
        self.before = None;
        self.rows = rows(list);
        self.current = list
            .and_then(|l| l["index"].as_u64())
            .and_then(|i| usize::try_from(i).ok())
            .unwrap_or(0)
            .min(self.rows.len().saturating_sub(1));
        self.cursor = self.current;
    }

    /// Takes a `nav.history` result that may differ from the rows only
    /// in their lines, as after a reload of a file not shown: the cursor
    /// and the filter stay when the entries are of the same files and
    /// the current one is the same; otherwise it is
    /// [`load`](History::load).
    pub(crate) fn relist(&mut self, list: &Value) {
        let rows = rows(Some(list));
        let same_files = rows.len() == self.rows.len()
            && rows
                .iter()
                .zip(&self.rows)
                .all(|(new, old)| new.name == old.name);
        let current = list["index"].as_u64().and_then(|i| usize::try_from(i).ok());
        if same_files && current == Some(self.current) {
            self.rows = rows;
        } else {
            self.load(Some(list));
        }
    }

    /// The indices of the rows the pane lists: those matching the
    /// filter.
    pub(crate) fn visible(&self) -> Vec<usize> {
        if let (false, Some(kept)) = (self.filter.is_empty(), &self.kept) {
            return kept.clone();
        }
        let names: Vec<&str> = self.rows.iter().map(|r| r.name.as_str()).collect();
        pathlamp_nav::filter_indices(&names, &self.filter)
    }

    /// The file names of the rows: what a fuzzy filter ranks.
    pub(crate) fn names(&self) -> Vec<String> {
        self.rows.iter().map(|r| r.name.clone()).collect()
    }

    /// Narrows the rows to those whose file name contains `text`,
    /// ignoring case (with `kept`, the indices a fuzzy match kept, to
    /// those), and moves the cursor to the nearest row left. The
    /// empty text lists every row and puts the cursor back where it was
    /// when the filter began.
    pub(crate) fn set_filter(&mut self, text: &str, kept: Option<Vec<usize>>) {
        if text.is_empty() {
            self.filter.clear();
            self.kept = None;
            if let Some(before) = self.before.take() {
                self.cursor = before.min(self.rows.len().saturating_sub(1));
            }
            return;
        }
        if self.filter.is_empty() {
            self.before = Some(self.cursor);
        }
        self.filter = text.to_owned();
        self.kept = kept;
        let visible = self.visible();
        if let Some(&at) = visible
            .iter()
            .find(|&&i| i >= self.cursor)
            .or(visible.last())
        {
            self.cursor = at;
        }
    }

    /// Moves the cursor to the listed row matching `text` after (before)
    /// it, wrapping around; `None` when no listed row matches.
    pub(crate) fn find(&mut self, text: &str, direction: pathlamp_nav::Direction) -> Option<usize> {
        let visible = self.visible();
        let names: Vec<&str> = visible
            .iter()
            .map(|&i| self.rows[i].name.as_str())
            .collect();
        let from = visible.iter().position(|&i| i == self.cursor).unwrap_or(0);
        let hit = pathlamp_nav::find(&names, from, text, direction)?;
        self.cursor = visible[hit];
        Some(self.cursor)
    }

    /// The place in `visible` of the row on the first of `body` rows:
    /// the list is scrolled to keep the cursor in the middle.
    fn first_listed(&self, visible: &[usize], body: usize) -> usize {
        let at = visible.iter().position(|&i| i == self.cursor).unwrap_or(0);
        at.saturating_sub(body / 2)
            .min(visible.len().saturating_sub(body))
    }

    /// The place among the listed rows, from 0 as `pane.move index`
    /// counts, of the row [`draw`] lists on row `row` of the pane's
    /// body (0 is the row below the title) when the body has `body`
    /// rows; `None` for a row that lists none.
    pub(crate) fn listed_at(&self, row: usize, body: usize) -> Option<usize> {
        let visible = self.visible();
        let place = self.first_listed(&visible, body).checked_add(row)?;
        (place < visible.len()).then_some(place)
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

/// Gives the row of the current entry the line the session has for it now.
/// Called whenever the session was told where the view is, so it reads that
/// entry and not the list.
pub(crate) fn refresh(session: &mut Session) {
    if !view_state(session).panes.is_open(NAME) {
        return;
    }
    let line = session.current_history_entry().map(|entry| entry.pos.line);
    let history = &mut view_state(session).history;
    if let Some((line, row)) = line.zip(history.rows.get_mut(history.current)) {
        row.line = line as u64;
    }
}

/// The rows of a `nav.history` result; none without one.
fn rows(list: Option<&Value>) -> Vec<Row> {
    list.and_then(|l| l["entries"].as_array())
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
        .unwrap_or_default()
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
    let visible = history.visible();
    let first = history.first_listed(&visible, body);
    let plain = view.theme.resolve("text");
    let list: Vec<PaneRow> = visible
        .iter()
        .skip(first)
        .take(body)
        .map(|&index| {
            let row = &history.rows[index];
            PaneRow {
                marker: if index == history.current { '*' } else { ' ' },
                depth: 0,
                fold: Fold::None,
                runs: vec![(format!("{}:{}", row.name, row.line), plain)],
                on: index == history.cursor,
            }
        })
        .collect();
    let look = Look {
        glyphs: view.glyphs,
        folds: false,
        plain,
        overlay: view.theme.resolve("cursor.line"),
        ellipsis: false,
    };
    pane_rows::draw(buffer, x, width, rows, &list, &look);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn list(entries: &[(&str, u64)], index: u64) -> Value {
        let entries: Vec<Value> = entries
            .iter()
            .map(|(path, line)| json!({"location": {"path": path, "pos": {"line": line}}}))
            .collect();
        json!({"entries": entries, "index": index})
    }

    #[test]
    fn relisting_moved_lines_keeps_the_cursor_and_the_filter() {
        let mut history = History::default();
        history.load(Some(&list(&[("/a", 1), ("/b", 20), ("/c", 3)], 2)));
        history.set_cursor(1);
        history.set_filter("b", None);

        history.relist(&list(&[("/a", 1), ("/b", 25), ("/c", 3)], 2));

        assert_eq!(history.rows[1].line, 25);
        assert_eq!((history.cursor(), history.filter.as_str()), (1, "b"));
    }

    #[test]
    fn relisting_other_entries_lists_them_afresh() {
        let mut history = History::default();
        history.load(Some(&list(&[("/a", 1), ("/b", 20)], 1)));
        history.set_cursor(0);

        history.relist(&list(&[("/a", 1), ("/c", 20), ("/d", 2)], 2));

        assert_eq!(history.names(), ["a", "c", "d"]);
        assert_eq!(history.cursor(), 2, "on the current entry");
    }
}
