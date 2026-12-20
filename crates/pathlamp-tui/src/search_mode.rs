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

use pathlamp_core::Session;
use serde_json::json;

use crate::held::HeldPlace;
use crate::view::{DocView, ViewState};

/// The history as the view last saw it: the entry the session is at, and
/// how many there are.
#[derive(Default)]
pub(crate) struct Moves {
    history: Option<(u64, usize)>,
    /// The place the search in the open prompt began at: a match typed
    /// on the way can scroll it off the screen, which moves the cursor,
    /// but not the place to come back to.
    origin: Option<Origin>,
}

/// The place a search began at, kept over the new layouts made while it
/// is typed ([`crate::held`]).
#[derive(Clone, Copy)]
pub(crate) struct Origin {
    place: HeldPlace,
    /// The layout line its cursor is on.
    row: usize,
}

/// How the session's location moved.
#[derive(Clone, Copy)]
pub(crate) enum Moved {
    /// A jump of any other kind.
    Jump,
    /// A search within the document; `typing` while the prompt is open.
    /// `origin` is where the search of the prompt began.
    Search {
        typing: bool,
        origin: Option<Origin>,
    },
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
        .expect("the session has the view extension (pathlamp_tui::register)");
    let unchanged = view.search.history.is_some() && view.search.history == now;
    view.search.history = now;
    let origin = view.search.origin.take();
    if !(unchanged || searched) {
        return Moved::Jump;
    }
    view.search.origin = origin.filter(|_| typing);
    Moved::Search { typing, origin }
}

impl ViewState {
    /// Keeps the place the active view shows as the one the search
    /// prompt that opens begins at.
    pub(crate) fn begin_search(&mut self) {
        let shown = self.active_mut();
        let place = shown.place_to_keep(None);
        self.search.origin = place.map(|place| self.active().origin_at(place));
    }

    /// Puts the active view back where a search began, in `rows` rows,
    /// scrolled sideways to `hscroll` as far as it can be.
    pub(crate) fn show_origin(&mut self, origin: Origin, hscroll: usize, rows: usize) {
        self.lay_out_sideways(hscroll);
        let shown = self.active_mut();
        shown.hscroll = hscroll;
        shown.show_again(origin.place, rows);
        let origin = shown.origin_at(origin.place);
        if let Some(kept) = &mut self.search.origin {
            *kept = origin;
        }
    }
}

/// What the view had before a search moved the location, to be put on
/// the place the search went to ([`DocView::land`]): its lines counted
/// over the whole document, which a search within it does not change.
pub(crate) struct Kept {
    typing: bool,
    top: usize,
    hscroll: usize,
    cursor: usize,
}

impl Kept {
    /// The sideways scroll the view had.
    pub(crate) fn hscroll(&self) -> usize {
        self.hscroll
    }
}

impl DocView {
    /// The origin of a search with `place` shown as the view stands.
    fn origin_at(&self, place: HeldPlace) -> Origin {
        Origin {
            place,
            row: self.global_cursor(),
        }
    }

    /// Where the search that moved the location began, when it is to be
    /// shown again for a move to a place `restored` with its view: in
    /// the cursor mode, for a search that is back there.
    pub(crate) fn search_origin(&self, moved: Moved, restored: bool) -> Option<Origin> {
        let Moved::Search { origin, .. } = moved else {
            return None;
        };
        self.column?;
        origin.filter(|_| restored)
    }

    /// What to keep of this view for a search that moved the location,
    /// if the cursor mode is on: its column and selection are kept.
    pub(crate) fn keep_for_search(&self, moved: Moved) -> Option<Kept> {
        let Moved::Search { typing, origin } = moved else {
            return None;
        };
        self.column?;
        let row = origin.map_or(self.global_cursor(), |origin| origin.row);
        Some(Kept {
            typing,
            top: self.global_top(),
            hscroll: self.hscroll,
            cursor: row,
        })
    }

    /// Puts the column cursor where the search left it, after the view
    /// was shown at the new location (`line` and `col`, with `restored`
    /// when it is one that was kept with its view: where the search
    /// began): on the match, unless the line is still being typed or the
    /// search was cancelled, when it is where it was. A match on the
    /// screen that was shown keeps the top. Returns the sideways scroll
    /// the view should end with; `hscroll` is the location's.
    pub(crate) fn land(
        &mut self,
        kept: Kept,
        hscroll: usize,
        (line, col): (usize, usize),
        restored: bool,
        rows: usize,
    ) -> usize {
        let landing = !restored && !kept.typing;
        let match_row = self.global_cursor();
        let mut top = self.global_top();
        if landing {
            self.place_column(line, col);
        }
        // Else the row it was on, which a restored location (the first
        // row of its line, maybe the spacer above the text) is not.
        let cursor = if landing {
            self.global_cursor()
        } else {
            kept.cursor
        };
        // The view is laid out as it was (see `follow`) and keeps its
        // sideways scroll through a search, as it keeps its top when
        // the match is on the screen that was shown; a restored
        // location has its own.
        let mut wanted = hscroll;
        if !restored {
            wanted = kept.hscroll;
            if (kept.top..kept.top + rows).contains(&match_row) {
                top = kept.top;
            }
        }
        self.settle_at(top, cursor, rows);
        if landing {
            self.reveal_cursor(rows, 0);
        }
        wanted
    }
}
