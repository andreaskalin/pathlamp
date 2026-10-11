//! Searching in the cursor mode: a search keeps the mode, and the
//! cursor goes where the search goes.
//!
//! Every move of the session's location is a jump that leaves the mode
//! ([`crate::view::follow`]), except a search within the document. That
//! is told apart from the other moves by what it does to the history:
//! `search.update`, `search.next`, `search.prev` and cancelling put the
//! location somewhere without a history entry, where a followed link,
//! `nav.back`, a mark and `nav.goto` push or step one. Accepting a
//! search is the one search that pushes an entry (the place the search
//! began at, and the match); the prompt says it was a search
//! ([`crate::prompt::take_searched`]).
//!
//! The search prompt keeps the mode while it is open ([`crate::column`]
//! leaves it for the other prompts). While the line is typed the column
//! cursor is where it was, if its row is on the screen the search
//! scrolls to; it moves to the match when the search is accepted and on
//! `n` and `N`, and cancelling puts it and the view back. The text
//! stays put when the match is on the screen already; else the view
//! scrolls as it does outside the mode.

use codeless_core::Session;
use serde_json::json;

use crate::view::{DocView, ViewState};

/// The history as the view last saw it: the entry the session is at, and
/// how many there are.
#[derive(Default)]
pub(crate) struct Moves {
    history: Option<(u64, usize)>,
    /// The layout line the cursor stood on when the search prompt
    /// opened: a match typed on the way can scroll it off the screen,
    /// which moves the cursor, but not the row to come back to.
    row: Option<usize>,
}

/// How the session's location moved.
#[derive(Clone, Copy)]
pub(crate) enum Moved {
    /// A jump of any other kind.
    Jump,
    /// A search within the document; `typing` while the prompt is open.
    Search { typing: bool, row: usize },
}

/// Tells how the location moved, and remembers the history for the
/// next move.
pub(crate) fn classify(session: &mut Session) -> Moved {
    let list = session.dispatch("nav.history", json!({})).ok();
    let now = list.map(|list| {
        let entries = list["entries"].as_array().map_or(0, Vec::len);
        (list["index"].as_u64().unwrap_or(0), entries)
    });
    let searched = crate::prompt::take_searched(session);
    let typing = crate::prompt::is_open(session);
    let view = session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)");
    let unchanged = view.search.history.is_some() && view.search.history == now;
    view.search.history = now;
    if !(unchanged || searched) {
        view.search.row = None;
        return Moved::Jump;
    }
    let here = view.active().cursor;
    let row = if typing {
        *view.search.row.get_or_insert(here)
    } else {
        view.search.row.take().unwrap_or(here)
    };
    Moved::Search { typing, row }
}

/// What the view had before a search moved the location, to be put on
/// the place the search went to ([`DocView::land`]).
pub(crate) struct Kept {
    typing: bool,
    top: usize,
    hscroll: usize,
    cursor: usize,
}

impl DocView {
    /// Whether layout line `index` starts at source line `line`.
    fn row_starts_at(&self, index: usize, line: usize) -> bool {
        self.layout
            .lines
            .get(index)
            .is_some_and(|row| row.source.start.line == line)
    }

    /// What to keep of this view for a search that moved the location,
    /// if the cursor mode is on: its column and selection are kept.
    pub(crate) fn keep_for_search(&self, moved: Moved) -> Option<Kept> {
        let Moved::Search { typing, row } = moved else {
            return None;
        };
        self.column?;
        Some(Kept {
            typing,
            top: self.top,
            hscroll: self.hscroll,
            cursor: row,
        })
    }

    /// Puts the column cursor where the search left it, after the view
    /// was shown at the new location (`line` and `col`, with `restored`
    /// when it is one that was kept with its view: where the search
    /// began): on the match, unless the line is still being typed or the
    /// search was cancelled, when it is where it was. A match on the
    /// screen that was shown keeps the top.
    pub(crate) fn land(
        &mut self,
        kept: Kept,
        (line, col): (usize, usize),
        restored: bool,
        rows: usize,
    ) {
        let landing = !restored && !kept.typing;
        let match_row = self.cursor;
        if landing {
            self.place_column(line, col);
        } else if !restored || self.row_starts_at(kept.cursor, line) {
            // The row it was on, with the sticky column the offset kept;
            // a restored location shows only the line, whose first row
            // may be the spacer above the text, so the row kept is used
            // when it is on that line.
            self.cursor = kept.cursor;
        }
        if !restored && (kept.top..kept.top + rows).contains(&match_row) {
            self.top = kept.top;
            self.hscroll = kept.hscroll;
        }
        self.settle(rows);
        if landing {
            self.reveal_cursor(rows, 0);
        }
    }
}
