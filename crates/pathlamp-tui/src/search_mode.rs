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
//! A search begun by command, with no prompt, has an origin as well
//! ([`ViewState::origin_by_command`]), with the cursor mode on and off.
//! The view goes back to it when the search is back where it began,
//! cancelled or without a match, and to nothing else. It outlives a jump
//! within the document.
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
use crate::window::row_holding;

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
    /// The path of the document the search in progress is in, as the view
    /// last saw it.
    live: Option<String>,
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
    /// The layout line at the top of the screen, in the same layout.
    top: usize,
    /// Whether a command began the search, not the search prompt.
    pub(crate) by_command: bool,
}

/// A move of the session's location that is a search within the document.
#[derive(Clone, Copy)]
pub(crate) struct Searched {
    /// Whether the prompt is open.
    pub(crate) typing: bool,
    /// Where the search began.
    pub(crate) origin: Option<Origin>,
    /// Whether a search begun by command is back at its origin, not at a
    /// match there.
    back: bool,
}

impl Origin {
    /// Whether the cursor mode was on where the search began.
    pub(crate) fn has_column(&self) -> bool {
        self.place.has_column()
    }

    /// Whether this is where the search that began at `start` did, taken in
    /// the cursor mode and counted in `revision`. An origin taken after a
    /// jump is where the view was then.
    fn is_at(&self, start: usize, revision: Option<u64>) -> bool {
        self.offset == start && self.revision == revision && self.place.has_column()
    }
}

impl Moves {
    /// The history entry the session was at when the view last followed.
    pub(crate) fn entry(&self) -> Option<u64> {
        self.history.map(|(entry, _)| entry)
    }

    /// Takes `list`, what `nav.history` returned, as the history the
    /// location last moved in, after entries were removed from it. With
    /// none, when the location has moved since, the next move is a jump.
    pub(crate) fn renumber(&mut self, list: Option<&Value>) {
        self.history = list.map(numbers);
    }
}

/// The entry the session is at and how many there are, of what
/// `nav.history` returned.
fn numbers(list: &Value) -> (u64, usize) {
    let entries = list["entries"].as_array().map_or(0, Vec::len);
    (list["index"].as_u64().unwrap_or(0), entries)
}

/// Tells whether the location moved by a search, `None` for a jump of any
/// other kind, and remembers the history for the next move.
pub(crate) fn classify(session: &mut Session) -> Option<Searched> {
    let list = session.dispatch("nav.history", json!({})).ok();
    let now = list.as_ref().map(numbers);
    let searched = crate::prompt::take_searched(session);
    let typing = crate::prompt::is_open(session);
    let prompted = typing && !crate::prompt::leaves_cursor_mode(session);
    let live = session.search_start().map(|start| start.path.clone());
    let current = session.current_location();
    // A search just cancelled has put the location where it began.
    let start = session.search_start().or(current);
    let start = start
        .filter(|start| current.is_some_and(|current| current.path == start.path))
        .map(|start| (start.path.clone(), start.pos));
    let at_start = start.as_ref().map(|(_, pos)| *pos) == current.map(|current| current.pos);
    let viewless = current.is_some_and(|current| current.view.is_none());
    let revision = session.current_plain().map(|document| document.revision);
    let generation = session.moved_generation();
    let view = view_state(session);
    let jumped = view.moved_since_shown(generation);
    let unchanged = view.search.history.is_some() && view.search.history == now;
    view.search.history = now;
    let seen = std::mem::replace(&mut view.search.live, live.clone());
    let path = &view.search.path;
    let origin = view.search.origin.take().filter(|origin| {
        start.as_ref().is_some_and(|(of, pos)| {
            path == of && (origin.revision != revision || origin.offset == pos.offset)
        })
    });
    let begun = live.is_some();
    if !(unchanged || searched) {
        view.search.origin = origin.filter(|origin| begun && origin.by_command);
        return None;
    }
    let origin = origin.or_else(|| {
        let (path, pos) = start?;
        if prompted {
            begun.then(|| view.origin_of(path, pos, revision))?
        } else {
            (begun && live != seen).then(|| view.origin_by_command(path, pos, revision))?
        }
    });
    view.search.origin = origin.filter(|origin| begun && (typing || origin.by_command));
    // The location is the one kept, with its view, if it had one; a match
    // at the same place has none.
    let by_command = origin.is_some_and(|origin| origin.by_command);
    let back = by_command && jumped && at_start && (!viewless || no_matches(session));
    Some(Searched {
        typing,
        origin,
        back,
    })
}

/// Whether the search has no match, or was cancelled.
fn no_matches(session: &mut Session) -> bool {
    let found = session.dispatch("search.matches", json!({}));
    found.is_ok_and(|found| found["matches"].as_array().is_some_and(Vec::is_empty))
}

/// Where a line typed in the search prompt left a view, in the cursor
/// mode. It is of the view while that stands there, also over new layouts
/// ([`DocView::stands_typed`]).
#[derive(Clone, Copy)]
pub(crate) struct Typed {
    pub(crate) anchor: Anchor,
    /// The offsets the search began at and is at, in the text shown.
    start: usize,
    found: usize,
    /// Whether the search went there in the text as written, while the plan
    /// of a reloaded document is made: another screen has the match once it
    /// is shown formatted ([`crate::format::refresh`]).
    as_written: bool,
    /// Whether a new layout or a lower screen has moved the view since: it
    /// is no longer where the line typed alone would have it.
    pub(crate) moved: bool,
}

/// Keeps where the view stands now as where the line being typed left it,
/// after [`crate::view::follow`] showed the search `moved` (`landed`), or
/// `held` the place over a reload; else, and with the cursor mode off, there
/// is no such place.
pub(crate) fn keep_typed(session: &mut Session, moved: Option<Searched>, landed: bool, held: bool) {
    let start = session.search_start().map(|start| start.pos.offset);
    let found = session.search_location().map(|found| found.pos.offset);
    let view = view_state(session);
    let last = view.active().typed;
    view.area_mut().typed = None;
    let shown = view.active_mut();
    let renewing = shown.format_renewed && shown.format_pending.is_some();
    let typed = start.zip(found);
    let typing = shown.column.is_some() && moved.is_some_and(|moved| moved.typing);
    let typed = typed.filter(|_| typing && (landed || held));
    shown.typed = typed.map(|(start, found)| Typed {
        anchor: shown.anchor(),
        start,
        found,
        as_written: renewing && (landed || last.is_some_and(|last| last.as_written)),
        moved: held && last.is_some_and(|last| last.moved),
    });
}

/// A place that a reload leaves as it is ([`over_reload`]).
#[derive(Clone, Copy)]
pub(crate) struct Stays {
    /// Where the cursor is in the new text.
    pub(crate) at: Pos,
    /// Whether the line is typed once more if the match is not on the
    /// screen after the reload.
    pub(crate) shows: bool,
}

/// Called by [`crate::view::follow`] with what [`classify`] said, when the
/// document `current` was reloaded while a line is typed in the cursor
/// mode. The session has only found the text it was at again. The view is
/// to be as if the line had been typed in the new text:
///
/// * where the search and the screen are in lines that the reload did not
///   change, it would have done what it did in the old. The place is the
///   one shown: returned as the cursor's in the new text;
/// * where something else has moved the view since (a new layout, a lower
///   screen), typing the line again would undo that: the place is the one
///   shown too, found again by its text. Only a match that the reload takes
///   off the screen, or brings, is gone to;
/// * else the session goes to where the search is in the new text, as when
///   a character is typed after the reload.
///
/// A view that the reader has moved since stays where it is, in the new text
/// too. A place that another command gave the session since the last
/// character, also in the same catch-up, is not the search's
/// ([`Session::search_location`]): it is found again as over any reload.
/// After the same text read again the next character goes on from the screen
/// shown, as it does without a reload; after another it goes on from the
/// origin.
pub(crate) fn over_reload(
    session: &mut Session,
    moved: Option<Searched>,
    current: &Current,
) -> Option<Stays> {
    let searched = session.search_start().map(|start| &start.path);
    let here = searched == Some(&current.path) && !current.is_generated();
    if !here || !moved.is_some_and(|moved| moved.typing) {
        return None;
    }
    let generation = session.moved_generation();
    let view = view_state(session);
    let jumped = view.moved_since_shown(generation);
    let screen = view.active_rows().unwrap_or(0);
    let shown = view.active();
    let reloaded =
        shown.id() == Some(current.id.as_str()) && shown.revision() != Some(current.revision);
    if !reloaded || shown.column.is_none() {
        return None;
    }
    let stood = shown.stands_typed();
    let (was, old) = (shown.revision(), shown.shown.clone()?);
    // Formatted now, or no longer, the same line has other rows.
    let asked = shown.format_asked;
    let formatted = shown.options.format.is_some() || shown.format_pending.is_some();
    let left = shown.typed.filter(|_| stood && !jumped).and_then(|typed| {
        let offset = shown.position()?.offset?;
        Some((typed, shown.source_shown()?, offset))
    });
    let shows = left.as_ref().is_some_and(|(typed, ..)| typed.moved)
        && shown.shows_match(screen) != Some(false);
    let will_be = |made| matches!(made, Format::Ready(_) | Format::Pending { .. });
    let same_rows = !asked || will_be(session.format()) == formatted;
    let start = session.search_start()?.pos.offset;
    let text = &session.current_plain()?.text;
    let same = !jumped && text.text() == old.text.text();
    let held = left.and_then(|(typed, rows, offset)| {
        let found = session.search_location()?.pos.offset;
        let shift = typed.shift((start, found), rows, old.text.text(), text.text());
        let at = match shift.filter(|_| same_rows) {
            Some(shift) => offset.checked_add_signed(shift)?,
            None if typed.moved => pathlamp_nav::re_anchor(&old.text, text, &[], &[], offset).0,
            None => return None,
        };
        let at = text.offset_to_pos(at).ok()?;
        Some(Stays { at, shows })
    });
    let origin = view_state(session).search.origin.as_mut();
    if let Some(origin) = origin.filter(|origin| same && origin.is_at(start, was)) {
        origin.revision = Some(current.revision);
    }
    // A character typed in the same catch-up, before the reload or after.
    if jumped || (stood && held.is_none()) {
        session.show_search();
    }
    held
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

    /// The place the active view shows as the origin of the search a
    /// command has begun at `start`; `None` unless the view and the session
    /// agree on the place.
    fn origin_by_command(
        &mut self,
        path: String,
        start: Pos,
        revision: Option<u64>,
    ) -> Option<Origin> {
        let (reported, line) = (self.reported, self.session_line);
        let shown = self.active_mut();
        let position = shown.position()?;
        let offset = position.offset.unwrap_or(start.offset);
        let agreed = reported == Some(position) && (line, offset) == (start.line, start.offset);
        if !agreed || shown.path.as_ref() != Some(&path) || shown.revision() != revision {
            return None;
        }
        let place = shown.place_to_keep(Some(line))?;
        let origin = Origin {
            by_command: true,
            ..shown.origin_at(place, start)
        };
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
        let Origin {
            place,
            line,
            by_command,
            ..
        } = origin;
        // The place is shown in the mode it was taken in; a mode turned on
        // or off since the command stays so.
        let (was, is) = (place.has_column(), shown.column.is_some());
        let turned = by_command && was != is;
        if turned {
            shown.column = was.then_some(pos.offset);
        }
        let origin = if origin.revision == shown.revision() {
            // The column cursor may have been turned on since.
            let column = shown.column;
            shown.show_again(place, rows);
            if by_command && shown.counts(&origin) {
                shown.show_top(origin.top, rows);
            }
            shown.column = shown.column.or(column);
            shown.origin_at(place, pos)
        } else {
            let lines = place.line.cast_signed() - line.cast_signed();
            let counted = pos.line.saturating_add_signed(lines);
            let HeldPlace { held, .. } = place;
            let place = shown.show_reloaded(held, counted, pos, held.on_character, rows);
            shown.origin_at(place, pos)
        };
        if turned && was {
            shown.end_column();
        } else if turned {
            // A record without a value to be on leaves it off.
            let _ = shown.column_on(&[]);
        }
        let origin = Origin {
            by_command,
            ..origin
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

    /// Whether something else than typing has moved the view from where the
    /// typed line left it.
    pub(crate) fn typed_and_moved(&self) -> bool {
        self.typed.is_some_and(|typed| typed.moved)
    }

    /// Whether the match of the line typed is on the `rows` rows shown;
    /// `None` when it has none. The window holds them, so it need not slide.
    pub(crate) fn shows_match(&self, rows: usize) -> Option<bool> {
        let typed = self.typed.filter(|typed| typed.found != typed.start)?;
        let text = &self.shown.as_ref()?.text;
        let found = text.offset_to_pos(typed.found).ok()?;
        let row = row_holding(&self.layout, found.line, found.offset);
        Some(row.is_some_and(|row| (self.top..self.top + rows).contains(&row)))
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
            top: self.global_top(),
            by_command: false,
        }
    }

    /// Where the search that moved the location began, and the sideways
    /// scroll to show it with, when the view may have to be put back
    /// there. A search begun by command: when it is back. One of the
    /// prompt: in the cursor mode, for a search that is back at it
    /// (`restored`, the sideways scroll its location was kept with), and
    /// for a match being typed, which is gone to from there when the rows
    /// have changed since ([`Self::counts`]).
    pub(crate) fn search_origin(
        &self,
        moved: Option<Searched>,
        restored: Option<usize>,
    ) -> Option<(Origin, usize)> {
        let Searched {
            typing,
            origin,
            back,
        } = moved?;
        let origin = origin?;
        if origin.by_command {
            let hscroll = restored.unwrap_or(origin.place.hscroll());
            return back.then_some((origin, hscroll));
        }
        self.column?;
        let scroll = restored.or(typing.then_some(self.hscroll))?;
        Some((origin, scroll))
    }

    /// Puts global line `top` at the top of the `rows` rows, also past the
    /// last full screen, where a step to a heading may put it, if the
    /// cursor is on the screen then. The place held is the same.
    fn show_top(&mut self, top: usize, rows: usize) {
        let cursor = self.global_cursor();
        if !(top..top + rows).contains(&cursor) {
            return;
        }
        self.place(top, cursor);
        let anchor = self.anchor();
        if let Some((held, _)) = &mut self.held {
            *held = anchor;
        }
    }

    /// Whether the row of `origin` is counted in the rows shown: in the
    /// same text, laid out in the same shape.
    pub(crate) fn counts(&self, origin: &Origin) -> bool {
        origin.revision == self.revision() && origin.shape == Some(self.shape())
    }

    /// What to keep of this view for a search that moved the location,
    /// if the cursor mode is on: its column and selection are kept.
    pub(crate) fn keep_for_search(&self, moved: Option<Searched>) -> Option<Kept> {
        let Searched { typing, origin, .. } = moved?;
        self.column?;
        // One begun by command only has the view go back to it.
        let origin = origin.filter(|origin| !origin.by_command);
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
