//! Searching in the cursor mode: a search keeps the mode, and the
//! cursor goes where the search goes.
//!
//! Every move of the session's location is a jump that leaves the mode
//! ([`crate::window_tests::oracle::view::follow`]), except a search within the document. That
//! is told apart from the other moves by what it does to the history:
//! `search.update`, `search.next`, `search.prev` and cancelling put the
//! location somewhere without a history entry, where a followed link,
//! `nav.back`, a mark and `nav.goto` push or step one. Accepting a
//! search is the one search that pushes an entry (the place the search
//! began at, and the match); the prompt says it was a search
//! ([`crate::window_tests::oracle::prompt::take_searched`]).
//!
//! The search prompt keeps the mode while it is open ([`crate::window_tests::oracle::column`]
//! leaves it for the other prompts). While the line is typed the column
//! cursor is where it was, if its row is on the screen the search
//! scrolls to; it moves to the match when the search is accepted and on
//! `n` and `N`, and cancelling puts it and the view back. The text
//! stays put when the match is on the screen already; else the view
//! scrolls as it does outside the mode.

use pathlamp_core::Session;
use serde_json::json;

use crate::window_tests::oracle::view::{DocView, ViewState};

/// The history as the view last saw it: the entry the session is at, and
/// how many there are.
#[derive(Default)]
pub(crate) struct Moves {
    history: Option<(u64, usize)>,
    /// The layout line the cursor stood on when the search prompt
    /// opened: a match typed on the way can scroll it off the screen,
    /// which moves the cursor, but not the row to come back to.
    row: Option<usize>,
    /// Where the search in progress began, when a command began it. Added
    /// after the freeze, as the window view has it
    /// ([`DocView::back_at`]).
    began: Option<Began>,
    /// Whether a search was in progress when the view last followed.
    live: bool,
}

/// The screen a search begun by command began on: rows of the layout,
/// which no step of the window tests changes.
#[derive(Clone, Copy)]
pub(crate) struct Began {
    /// The offset the session has the search begin at.
    offset: usize,
    top: usize,
    cursor: usize,
    hscroll: usize,
    column: Option<usize>,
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
    let searched = crate::window_tests::oracle::prompt::take_searched(session);
    let typing = crate::window_tests::oracle::prompt::is_open(session);
    let view = session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)");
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

/// After [`classify`], before the view moves: the screen to go back to
/// when a search begun by command is back where it began, cancelled or
/// without a match, not at a match there.
pub(crate) fn back(session: &mut Session, moved: Moved) -> Option<Began> {
    let live = session.search_start().map(|start| start.pos.offset);
    let at = session.current_location()?;
    let (offset, viewless) = (at.pos.offset, at.view.is_none());
    let searched = matches!(moved, Moved::Search { typing: false, .. });
    let view = session.state_mut::<ViewState>()?;
    let seen = std::mem::replace(&mut view.search.live, live.is_some());
    if let Some(start) = live.filter(|_| searched && !seen) {
        let shown = view.active();
        view.search.began = Some(Began {
            offset: start,
            top: shown.top,
            cursor: shown.cursor,
            hscroll: shown.hscroll,
            column: shown.column,
        });
    }
    let began = view.search.began;
    if live.is_none() {
        view.search.began = None;
    }
    let began = began.filter(|began| searched && began.offset == offset)?;
    let found = session.dispatch("search.matches", json!({})).ok()?;
    let none = found["matches"].as_array().is_some_and(Vec::is_empty);
    (none || !viewless).then_some(began)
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
    /// Shows the screen a search began on again; the cursor mode stays on
    /// or off. Returns whether it was turned on or off since. Added after
    /// the freeze, as the window view has it: the oracle is the reference
    /// for windowing, not for where a search goes back to.
    pub(crate) fn back_at(&mut self, began: Began) -> bool {
        self.top = began.top;
        self.cursor = began.cursor;
        self.hscroll = began.hscroll;
        let on = self.column.is_some();
        self.column = began.column.filter(|_| on);
        if on {
            self.column_on(&[]);
        }
        on != began.column.is_some()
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
        } else {
            // The row it was on, which a restored location (the first
            // row of its line, maybe the spacer above the text) is not.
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
