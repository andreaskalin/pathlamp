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
//!
//! The place a search began at ([`Origin`]) is taken when its prompt
//! opens, or when the view first sees that a script has begun another
//! search under it, and kept as any place is over a new layout
//! ([`crate::held`]). It is of that one search of the session and of its
//! document. Cancelling shows it again. So does the next match typed
//! after the rows have changed, before the view goes to the match: the
//! cursor's row is counted anew, and the text stays put when the match is
//! on the screen the search began on.
//!
//! A reload while the line is typed leaves the view as if the line had been
//! typed in the new text ([`over_reload`]): where it is while the lines it
//! shows and the match are the same, else where the search in the new text
//! puts it, from the place it began at.

use std::ops::Range;

use pathlamp_core::{Format, Session};
use pathlamp_text::Pos;
use serde_json::{Value, json};

use crate::held::{Anchor, HeldPlace, Shape};
use crate::view::{Current, DocView, ViewState, view_state};

/// The history as the view last saw it: the entry the session is at, and
/// how many there are.
#[derive(Default)]
pub(crate) struct Moves {
    history: Option<(u64, usize)>,
    /// The place the search in the open prompt began at: a match typed
    /// on the way can scroll it off the screen, which moves the cursor,
    /// but not the place to come back to.
    origin: Option<Origin>,
    /// The path of the document the origin is in.
    path: String,
}

/// The place a search began at, kept over the new layouts made while it
/// is typed ([`crate::held`]).
#[derive(Clone, Copy)]
pub(crate) struct Origin {
    place: HeldPlace,
    /// The source line and the offset the session has it at, and the
    /// revision of the document that these and `place` are counted in.
    line: usize,
    offset: usize,
    revision: Option<u64>,
    /// The layout line its cursor is on, in a layout of `shape`; `None`
    /// when rows changed in the same shape ([`ViewState::recount_origin`]).
    row: usize,
    shape: Option<Shape>,
    /// The column a reload left the view with, which is the one of its row
    /// shown. The next match is gone to with the one the search began with,
    /// unless the reader has chosen another since.
    reloaded: Option<usize>,
}

/// A move of the session's location that is a search within the document.
#[derive(Clone, Copy)]
pub(crate) struct Searched {
    /// Whether the prompt is open.
    pub(crate) typing: bool,
    /// Where the search of the prompt began.
    pub(crate) origin: Option<Origin>,
}

impl Moves {
    /// The history entry the session was at when the view last followed.
    pub(crate) fn entry(&self) -> Option<u64> {
        self.history.map(|(entry, _)| entry)
    }
}

/// Tells whether the location moved by a search, `None` for a jump of any
/// other kind, and remembers the history for the next move.
pub(crate) fn classify(session: &mut Session) -> Option<Searched> {
    let list = session.dispatch("nav.history", json!({})).ok();
    let now = list.map(|list| {
        let entries = list["entries"].as_array().map_or(0, Vec::len);
        (list["index"].as_u64().unwrap_or(0), entries)
    });
    let searched = crate::prompt::take_searched(session);
    let typing = crate::prompt::is_open(session);
    let live = session.search_start().is_some();
    let current = session.current_location();
    // A search just cancelled has put the location where it began.
    let start = session.search_start().or(current);
    let start = start
        .filter(|start| current.is_some_and(|current| current.path == start.path))
        .map(|start| (start.path.clone(), start.pos));
    let revision = session.current_plain().map(|document| document.revision);
    let view = session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)");
    let unchanged = view.search.history.is_some() && view.search.history == now;
    view.search.history = now;
    let origin = view.search.origin.take();
    if !(unchanged || searched) {
        return None;
    }
    let begun = typing && live;
    let origin = start.and_then(|(path, pos)| {
        let same = |origin: &Origin| {
            view.search.path == path && (origin.revision != revision || origin.offset == pos.offset)
        };
        match origin.filter(same) {
            None if begun => view.origin_of(path, pos, revision),
            origin => origin,
        }
    });
    view.search.origin = origin.filter(|_| begun);
    Some(Searched { typing, origin })
}

/// What a line typed in the search prompt did in a view, in the cursor
/// mode.
#[derive(Clone, Copy)]
pub(crate) struct Typed {
    /// Where it left the view, also over new layouts
    /// ([`DocView::stands_typed`]); `None` when the reader had moved the
    /// view before a reload.
    pub(crate) anchor: Option<Anchor>,
    /// The offsets the search began at and is at, in the text shown.
    start: usize,
    found: usize,
    /// Whether the search went there in the text as written, while the plan
    /// of a reloaded document is made: another screen has the match once it
    /// is shown formatted ([`crate::format::refresh`]).
    as_written: bool,
}

/// Keeps where the view stands now as where the line being typed left it,
/// after [`crate::view::follow`] showed the search `moved` (`landed`), or held
/// the place over a reload that left it `unmoved`; else, and with the cursor
/// mode off, there is no such place.
pub(crate) fn keep_typed(
    session: &mut Session,
    moved: Option<Searched>,
    landed: bool,
    unmoved: Option<&Unmoved>,
) {
    let start = session.search_start().map(|start| start.pos.offset);
    let found = session.search_location().map(|found| found.pos.offset);
    let view = view_state(session);
    let last = view.active().typed;
    view.area_mut().typed = None;
    let shown = view.active_mut();
    let renewing = shown.format_renewed && shown.format_pending.is_some();
    let typed = start.zip(found);
    let typing = shown.column.is_some() && moved.is_some_and(|moved| moved.typing);
    let typed = typed.filter(|_| typing && (landed || unmoved.is_some()));
    let stands = landed || unmoved.is_some_and(|unmoved| unmoved.stood);
    shown.typed = typed.map(|(start, found)| Typed {
        anchor: stands.then(|| shown.anchor()),
        start,
        found,
        as_written: renewing && (landed || last.is_some_and(|last| last.as_written)),
    });
}

/// What a reload left as it was around a line being typed
/// ([`over_reload`]): the same lines, further down or up in the text.
pub(crate) struct Unmoved {
    /// The cursor's place in the new text.
    pub(crate) pos: Pos,
    /// How far the lines moved, in bytes and in lines.
    bytes: isize,
    lines: isize,
    /// The offset the search began at, in the new text.
    start: usize,
    /// The layout line the cursor was on, and the column cursor's offset.
    row: usize,
    column: Option<usize>,
    /// Whether the view stood where typing left it.
    stood: bool,
}

/// Called by [`crate::view::follow`] with what [`classify`] said, when the
/// document `current` was reloaded while a line is typed in the cursor
/// mode. The session has only found the text it was at again. The view is
/// to be as if the line had been typed in the new text:
///
/// * where the search and the screen are in lines that the reload did not
///   change, it would have done what it did in the old. The place is the
///   one shown, and returned;
/// * else the session goes to where the search is in the new text, as when
///   a character is typed after the reload.
///
/// A view that the reader has moved since stays where it is, in the new text
/// too, and so does one that a command has moved elsewhere.
pub(crate) fn over_reload(
    session: &mut Session,
    moved: Option<Searched>,
    current: &Current,
) -> Option<Unmoved> {
    let searched = session.search_start().map(|start| &start.path);
    let here = searched == Some(&current.path) && !current.is_generated();
    if !here || !moved.is_some_and(|moved| moved.typing) {
        return None;
    }
    let generation = session.moved_generation();
    // A character typed or a jump after the reload is where it is to be; one
    // typed before it was found again by its text, which keeps its anchor.
    let found_again = session
        .current_location()
        .is_some_and(|location| location.anchor.is_some());
    let view = view_state(session);
    let jumped = view.moved_since_shown(generation);
    let shown = view.active();
    let reloaded =
        shown.id() == Some(current.id.as_str()) && shown.revision() != Some(current.revision);
    if !reloaded || shown.column.is_none() {
        return None;
    }
    let stood = shown.stands_typed();
    let (row, column) = (shown.global_cursor(), shown.column);
    // Formatted now, or no longer, the same line has other rows.
    let asked = shown.format_asked;
    let formatted = shown.options.format.is_some() || shown.format_pending.is_some();
    let left = shown.typed.filter(|_| !jumped).and_then(|typed| {
        let offset = shown.position()?.offset?;
        Some((typed, shown.shown.clone()?, shown.source_shown()?, offset))
    });
    let will_be = |made| matches!(made, Format::Ready(_) | Format::Pending { .. });
    let left = left.filter(|_| !asked || will_be(session.format()) == formatted);
    let unmoved = left.and_then(|(typed, old, rows, offset)| {
        let start = session.search_start()?.pos;
        let found = session.search_location()?.pos.offset;
        let text = &session.current_plain()?.text;
        let began = old.text.offset_to_pos(typed.start).ok()?;
        let bytes = typed.shift((start.offset, found), rows, old.text.text(), text.text())?;
        Some(Unmoved {
            pos: text.offset_to_pos(offset.checked_add_signed(bytes)?).ok()?,
            bytes,
            lines: start.line.cast_signed() - began.line.cast_signed(),
            start: start.offset,
            row,
            column,
            stood,
        })
    });
    let again = if jumped {
        found_again
    } else {
        stood && unmoved.is_none()
    };
    if again {
        session.show_search();
    }
    unmoved
}

impl Typed {
    /// How far the lines from the first to the last of `rows` (offsets in
    /// `old`) and of the search have moved in `new`, where the search began
    /// at `start` and is at `found`; `None` when one of them changed, or the
    /// search is elsewhere.
    fn shift(
        self,
        (start, found): (usize, usize),
        rows: Range<usize>,
        old: &str,
        new: &str,
    ) -> Option<isize> {
        let shift = start.cast_signed() - self.start.cast_signed();
        if self.found.checked_add_signed(shift) != Some(found) {
            return None;
        }
        let first = rows.start.min(self.start).min(self.found);
        let last = rows.end.max(self.start).max(self.found);
        let first = old[..first].rfind('\n').map_or(0, |at| at + 1);
        let last = old[last..].find('\n').map_or(old.len(), |at| last + at);
        let (from, to) = (
            first.checked_add_signed(shift)?,
            last.checked_add_signed(shift)?,
        );
        let whole = (from == 0 || new.as_bytes().get(from - 1) == Some(&b'\n'))
            && new.as_bytes().get(to).is_none_or(|&end| end == b'\n');
        (whole && new.get(from..to)? == &old[first..last]).then_some(shift)
    }
}

/// Puts the view where the line typed leaves it in the rows shown now.
pub(crate) fn type_again(session: &mut Session) {
    session.show_search();
    crate::view::follow(session);
}

impl ViewState {
    /// Keeps the place shown as the origin of the search the prompt has
    /// begun at `location`, before the view moves.
    pub(crate) fn begin_search(&mut self, location: &Value) {
        let path = location["path"].as_str().map(str::to_owned);
        let pos = serde_json::from_value(location["pos"].clone()).ok();
        let revision = self.active().revision();
        self.search.origin = path
            .zip(pos)
            .and_then(|(path, pos)| self.origin_of(path, pos, revision));
    }

    /// The place the active view shows as the origin of the search that
    /// begins at `start` in the document at `path`; `None` when the
    /// view is elsewhere. `revision` is the session's: the view may show
    /// the text before a reload still.
    fn origin_of(&mut self, path: String, start: Pos, revision: Option<u64>) -> Option<Origin> {
        let shown = self.active_mut();
        let position = shown.position()?;
        let line = shown.told_line(position);
        let offset = position.offset.unwrap_or(start.offset);
        let here = (line, offset) == (start.line, start.offset);
        if shown.path.as_ref() != Some(&path) || (shown.revision() == revision && !here) {
            return None;
        }
        let place = shown.place_to_keep(Some(line))?;
        let origin = shown.origin_at(
            place,
            Pos {
                line,
                offset,
                ..start
            },
        );
        self.search.path = path;
        Some(origin)
    }

    /// The rows of the area to the end of the block a search began in.
    pub(crate) fn origin_rows(&mut self) -> Option<usize> {
        let row = self.search.origin?.row;
        Some(self.area_mut().lines_through(row))
    }

    /// Has the row a search began on counted anew, unless the area has as
    /// many rows to the end of its block as `before`
    /// ([`Self::origin_rows`]), when more links were woven in.
    pub(crate) fn recount_origin(&mut self, before: Option<usize>) {
        let after = self.origin_rows();
        if let Some(origin) = self.search.origin.as_mut().filter(|_| before != after) {
            origin.shape = None;
        }
    }

    /// After the place shown was held over a reload that left `unmoved` as
    /// it was: the origin is of the new text, if its row was counted in rows
    /// of the same shape. The next character then goes on from the screen
    /// shown, as it does without a reload.
    pub(crate) fn go_on_typing(&mut self, unmoved: &Unmoved) {
        let shown = self.active();
        let (shape, revision, column) = (shown.shape(), shown.revision(), shown.column);
        let rows = shown.global_cursor().cast_signed() - unmoved.row.cast_signed();
        let Some(origin) = &mut self.search.origin else {
            return;
        };
        let Unmoved {
            lines,
            bytes,
            start,
            ..
        } = *unmoved;
        // An origin taken after a jump is where the view was, not the search.
        let at_start = origin.offset.checked_add_signed(bytes) == Some(start);
        let began = origin.place.column();
        if !at_start || began.is_none() || origin.shape != Some(shape) {
            return;
        }
        let chosen = unmoved.column != began && unmoved.column != origin.reloaded;
        origin.reloaded = column.filter(|_| !chosen);
        origin.revision = revision;
        origin.row = origin.row.saturating_add_signed(rows);
        origin.line = origin.line.saturating_add_signed(lines);
        origin.offset = start;
        origin.place = origin.place.further(lines, bytes, start);
    }

    /// Puts the active view back where a search began, in `rows` rows,
    /// scrolled sideways to `hscroll` as far as it can be. `pos` is where
    /// the session has the search begin, found again when the document was
    /// reloaded since. Returns the origin in the layout shown.
    pub(crate) fn show_origin(
        &mut self,
        origin: Origin,
        pos: Pos,
        hscroll: usize,
        rows: usize,
    ) -> Origin {
        self.lay_out_sideways(hscroll);
        let shown = self.active_mut();
        shown.hscroll = hscroll;
        let Origin { place, line, .. } = origin;
        let origin = if origin.revision == shown.revision() {
            // The column cursor may have been turned on since.
            let column = shown.column;
            shown.show_again(place, rows);
            shown.column = shown.column.or(column);
            shown.origin_at(place, pos)
        } else {
            let lines = place.line.cast_signed() - line.cast_signed();
            let counted = pos.line.saturating_add_signed(lines);
            let HeldPlace { held, .. } = place;
            let place = shown.show_reloaded(held, counted, pos, held.on_character, rows);
            shown.origin_at(place, pos)
        };
        if let Some(kept) = &mut self.search.origin {
            *kept = origin;
        }
        origin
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
    /// Whether the view stands where a typed line left it in the text as
    /// written, of a document that is formatted once its plan is made.
    pub(crate) fn typed_as_written(&self) -> bool {
        self.stands_typed() && self.typed.is_some_and(|typed| typed.as_written)
    }

    /// The source from the top row to the cursor's.
    fn source_shown(&self) -> Option<Range<usize>> {
        let top = self.layout.lines.get(self.top)?.source.start.offset;
        let end = self.layout.lines.get(self.cursor)?.source.end.offset;
        Some(top..end.max(top))
    }

    /// The origin of a search with `place` shown as the view stands, which
    /// the session has at `pos`.
    fn origin_at(&self, place: HeldPlace, pos: Pos) -> Origin {
        Origin {
            place,
            line: pos.line,
            offset: pos.offset,
            revision: self.revision(),
            row: self.global_cursor(),
            shape: Some(self.shape()),
            reloaded: None,
        }
    }

    /// Where the search that moved the location began, and the sideways
    /// scroll to show it with, when the view may have to be put back
    /// there: in the cursor mode, for a search that is back at it
    /// (`restored`, the sideways scroll its location was kept with), and
    /// for a match being typed, which is gone to from there when the rows
    /// have changed since ([`Self::counts`]).
    pub(crate) fn search_origin(
        &self,
        moved: Option<Searched>,
        restored: Option<usize>,
    ) -> Option<(Origin, usize)> {
        let Searched { typing, origin } = moved?;
        self.column?;
        let origin = origin?;
        let scroll = restored.or(typing.then_some(self.hscroll))?;
        Some((origin, scroll))
    }

    /// Whether the row of `origin` is counted in the rows shown: in the
    /// same text, laid out in the same shape.
    pub(crate) fn counts(&self, origin: &Origin) -> bool {
        origin.revision == self.revision() && origin.shape == Some(self.shape())
    }

    /// Puts the column cursor in the column the search of `origin` began
    /// with, if the one it has is only what a reload left.
    pub(crate) fn resume_column(&mut self, origin: &Origin) {
        if origin.reloaded.is_some() && origin.reloaded == self.column {
            self.column = origin.place.column();
        }
    }

    /// What to keep of this view for a search that moved the location,
    /// if the cursor mode is on: its column and selection are kept.
    pub(crate) fn keep_for_search(&self, moved: Option<Searched>) -> Option<Kept> {
        let Searched { typing, origin } = moved?;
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
