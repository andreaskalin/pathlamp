//! Searching: where a search has the view go, and where it goes back to.
//!
//! Every move of the session's location is a jump ([`crate::view::follow`]),
//! except a search within the document. That is told apart from the other
//! moves by what it does to the history: `search.update`, `search.next`,
//! `search.prev` and cancelling put the location somewhere without a
//! history entry, where a followed link, `nav.back`, a mark and `nav.goto`
//! push or step one. Accepting a search is the one search that pushes an
//! entry (the place the search began at, and the match); the session says
//! it was a search (`Session::search_accepted`), however it was accepted.
//!
//! **The place a search began at** ([`Origin`]) is the one the view showed
//! then, and there is one rule for it, with the cursor mode on or off,
//! whether the search prompt or a command began the search:
//!
//! * it is taken once for each search of the session, which has a number
//!   (`Session::search_number`), when the view stands where the search
//!   begins: as the prompt opens, or before the view first follows a
//!   search that a command began. The prompt ends a search left in
//!   progress and begins one of its own at the place shown;
//! * it is kept as any place is over a new layout and a reload
//!   ([`crate::held`]), and over a jump within the document, until the
//!   search ends;
//! * the view shows it again when the search is back at it, cancelled or
//!   without a match (`Session::search_returned`), and for nothing else.
//!   Opening the prompt is a search with no match, so it moves nothing.
//!
//! **What a search takes** ([`Took`]) is remembered with that place: the
//! record view, which closes as the location moves, the focus of the
//! directory pane over a document that is no listing, and where in its line
//! the session's cursor was. They are given back when the search has ended
//! at the place, not while it is typed, unless another document was shown.
//!
//! **In the cursor mode** a jump leaves the mode and a search does not. The
//! mode stays while the search prompt is open, as for any prompt
//! ([`crate::column`]). While the line is typed the column cursor is
//! where it was, if its row is on the screen the search scrolls to; it
//! moves to the match when the search is accepted and on `n` and `N`, and
//! cancelling puts it back. The text stays put when the match is on the
//! screen already; else the view scrolls as it does outside the mode. As
//! that depends on the screen the search is typed from, the next match
//! typed after the rows have changed is gone to from the origin.
//!
//! **A block that is drawn** is shown as its source while a search has a
//! match in it ([`crate::opened`]), so a search changes the rows. The rows of
//! the origin are those of the blocks that were open when the search began.
//! Each pattern goes from there: the block it opens stays on its row of that
//! screen when the match fits below, whatever the letters before opened.
//!
//! A reload while the line is typed leaves the view as if the line had been
//! typed in the new text ([`over_reload`]): where it is while the match is
//! the same and on the screen, else where the search in the new text puts it,
//! from the place it began at.

use std::ops::Range;

use pathlamp_core::{Format, Session};
use pathlamp_nav::ReAnchor;
use pathlamp_text::Pos;
use serde_json::{Value, json};

use crate::held::{Anchor, Character, HeldPlace, Shape};
use crate::record::RecordOn;
use crate::view::{Current, DocView, ViewState, view_state};

/// The history as the view last saw it: the entry the session is at, and
/// how many there are.
#[derive(Default)]
pub(crate) struct Moves {
    history: Option<(u64, usize)>,
    /// The place the search in progress began at.
    origin: Option<Origin>,
    /// What it took there.
    took: Took,
    /// The path of the document the origin is in.
    path: String,
    /// The number of the search in progress, as the view last saw it.
    live: Option<u64>,
    /// The generation at which the session was when the view last went back
    /// to the origin: laid out again with no move since, it stays.
    back_at: Option<u64>,
}

/// The place a search began at, kept over the new layouts made while it is
/// in progress ([`crate::held`]).
#[derive(Clone, Copy)]
pub(crate) struct Origin {
    place: HeldPlace,
    /// The source line and the offset the session has it at, and the
    /// revision of the document that these and `place` are counted in.
    line: usize,
    offset: usize,
    revision: Option<u64>,
    /// The revision that the search began in.
    began_in: Option<u64>,
    /// The layout line its cursor is on, in a layout of `shape`; `None`
    /// when rows changed in the same shape ([`ViewState::recount_origin`]).
    row: usize,
    shape: Option<Shape>,
    /// What tells that layout from one with more formulas laid out
    /// ([`crate::waiting::Waiting::brought`]).
    brought: u64,
    /// The layout line at the top of the screen, in the same layout.
    top: usize,
    /// That line and the rows of the screen, when it was past the last full
    /// screen.
    past_end: Option<(usize, usize)>,
    /// The number of the search (`Session::search_number`).
    number: u64,
    /// What became of the character at `offset`, in the text shown last.
    character: Character,
}

/// What a search takes as it begins, to be given back when it has ended
/// where it began ([`give_back`]).
#[derive(Default)]
struct Took {
    /// The number of the search.
    number: u64,
    /// The record view, when it was on.
    record: Option<RecordOn>,
    /// Whether a command turned the record view on since.
    record_asked: bool,
    /// Whether the directory pane had the focus over another document.
    focus: bool,
    /// The offset of the session's cursor, when the prompt had the search
    /// begin elsewhere in its line.
    at: Option<usize>,
}

/// A move of the session's location that is a search within the document.
#[derive(Clone, Copy)]
pub(crate) struct Searched {
    /// Whether the search prompt is open: the search is being typed.
    pub(crate) typing: bool,
    /// Where the search began.
    pub(crate) origin: Option<Origin>,
}

impl Searched {
    /// The sideways scroll that `shown`, the view, had where the search began
    /// that is being typed: each letter starts from there.
    pub(crate) fn typed_from(&self, shown: &DocView) -> Option<usize> {
        let origin = self.origin.filter(|_| self.typing)?;
        Some(origin.sideways_in(shown, origin.hscroll()))
    }
}

/// Whether the view goes back to where the search `moved` began: the search
/// has just put the location there, not at a match there.
pub(crate) fn is_back(session: &mut Session, moved: Option<Searched>) -> bool {
    let origin = moved.and_then(|moved| moved.origin);
    let returned = session.search_returned();
    let generation = session.moved_generation();
    let went = &mut view_state(session).search.back_at;
    origin.is_some_and(|origin| returned == Some(origin.number))
        && went.replace(generation) != Some(generation)
}

impl Origin {
    /// Whether the cursor mode was on where the search began.
    pub(crate) fn has_column(&self) -> bool {
        self.place.has_column()
    }

    /// The sideways scroll it was taken with.
    pub(crate) fn hscroll(&self) -> usize {
        self.place.hscroll()
    }

    /// `hscroll`, a sideways scroll of the place, in the view `shown`: the left
    /// edge when the place was taken in the other view of the document, where
    /// its columns say nothing.
    fn sideways_in(&self, shown: &DocView, hscroll: usize) -> usize {
        let same = self.shape.is_none_or(|shape| shown.is_view_of(&shape));
        if same { hscroll } else { 0 }
    }

    /// The layout line at the top of the screen, in the layout it was last
    /// counted in.
    pub(crate) fn top(&self) -> usize {
        self.top
    }

    /// This place, to be shown in the text of a reload, which `places` is
    /// of.
    pub(crate) fn in_another_text(self, places: &ReAnchor) -> Self {
        Origin {
            revision: None,
            character: self.character.after(places),
            ..self
        }
    }

    /// Whether the search began in `revision` of the document: there was no
    /// reload since.
    pub(crate) fn is_in(&self, revision: u64) -> bool {
        self.began_in == Some(revision)
    }

    /// Whether this is where the search that began at `start` did, counted
    /// in `revision`.
    fn is_at(&self, start: usize, revision: Option<u64>) -> bool {
        self.offset == start && self.revision == revision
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

    /// A command said where the focus is: it stays there when the search in
    /// progress ends.
    pub(crate) fn focus_said(&mut self) {
        self.took.focus = false;
    }

    /// A command turned the record view `on` or off: so it is when the search
    /// in progress ends.
    pub(crate) fn record_said(&mut self, on: bool) {
        self.took.record_asked = on;
        if !on {
            self.took.record = None;
        }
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
    let searched = session.search_accepted();
    let typing = crate::prompt::is_searching(session);
    let live = session.search_number();
    let returned = session.search_returned();
    let moved = session.moved_generation();
    let current = session.current_location();
    // A search just cancelled has put the location where it began.
    let start = session.search_start().or(current);
    let start = start
        .filter(|start| current.is_some_and(|current| current.path == start.path))
        .map(|start| (start.path.clone(), start.pos));
    let revision = session.current_plain().map(|document| document.revision);
    let view = view_state(session);
    // Whether a search that is no longer in progress was cancelled since the
    // view last looked, which may not have seen it at all.
    let gone = view.moved_since_shown(moved);
    let unchanged = view.search.history.is_some() && view.search.history == now;
    view.search.history = now;
    let seen = std::mem::replace(&mut view.search.live, live);
    if start.as_ref().map(|(path, _)| path) != Some(&view.search.path) {
        view.search.took = Took::default();
    }
    let path = &view.search.path;
    let origin = view.search.origin.take().filter(|origin| {
        live.or(returned) == Some(origin.number)
            && start.as_ref().is_some_and(|(of, pos)| {
                path == of && (origin.revision != revision || origin.offset == pos.offset)
            })
    });
    if !(unchanged || searched) {
        view.search.origin = origin.filter(|_| live.is_some());
        return None;
    }
    let origin = origin.or_else(|| {
        let begun = live.or(returned.filter(|_| gone));
        let number = begun.filter(|&number| Some(number) != seen)?;
        let (path, pos) = start?;
        view.taken_by(number, path, pos, revision)
    });
    view.search.origin = origin.filter(|_| live.is_some());
    Some(Searched { typing, origin })
}

/// Where a line typed in the search prompt left a view. It is of the view
/// while that stands there, also over new layouts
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
/// `held` the place over a reload; else there is no such place.
pub(crate) fn keep_typed(session: &mut Session, moved: Option<Searched>, landed: bool, held: bool) {
    let start = session.search_start().map(|start| start.pos.offset);
    let found = session.search_location().map(|found| found.pos.offset);
    let view = view_state(session);
    let last = view.active().typed;
    view.area_mut().typed = None;
    let shown = view.active_mut();
    let renewing = shown.format_renewed && shown.format_pending.is_some();
    let typed = start.zip(found);
    let typing = moved.is_some_and(|moved| moved.typing);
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

/// Whether the view waits for the match of the line being typed in the text
/// of a reload: until it is known the view stays as it is, the text shown
/// before included, and then it follows the reload and the match at once
/// ([`over_reload`]). Another command that moves the location ends that.
pub(crate) fn waits(session: &mut Session) -> bool {
    session.search_is_behind() && crate::prompt::is_searching(session)
}

/// Called by [`crate::view::follow`] with what [`classify`] said, when the
/// document `current` was reloaded while a line is typed. The session has
/// only found the text it was at again. The view is to be as if the line
/// had been typed in the new text:
///
/// * where the search and the screen are in lines that the reload did not
///   change, it would have done what it did in the old. The place is the
///   one shown: returned as the cursor's in the new text;
/// * where the match was on the screen and is the same in the new text, the
///   place is the one shown too, found again by its text, the column cursor
///   included, whatever else has changed;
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
    if !reloaded {
        return None;
    }
    let stood = shown.stands_typed();
    let (was, old) = (shown.revision(), shown.shown.clone()?);
    // Formatted now, or no longer, the same line has other rows.
    let asked = shown.format_asked;
    let formatted = shown.options.format.is_some() || shown.format_pending.is_some();
    let left = shown
        .typed
        .filter(|_| stood && !jumped)
        .and_then(|typed| Some((typed, shown.source_shown()?, shown.text_at_cursor()?)));
    let match_shown = shown.shows_match(screen);
    let will_be = |made| matches!(made, Format::Ready(_) | Format::Pending { .. });
    let same_rows = !asked || will_be(session.format()) == formatted;
    let start = session.search_start()?.pos.offset;
    let text = &session.current_plain()?.text;
    let same = !jumped && text.text() == old.text.text();
    let held = left.and_then(|(typed, rows, offset)| {
        let found = session.search_location()?.pos.offset;
        let shift = typed.shift((start, found), rows, old.text.text(), text.text());
        let places = ReAnchor::new(&old.text, text, &[], &[]);
        let again = |at| places.place(at).0;
        let seen = same_rows && match_shown == Some(true);
        let (at, shows) = match shift.filter(|_| same_rows) {
            Some(shift) => (offset.checked_add_signed(shift)?, typed.moved),
            None if typed.moved || (seen && again(typed.found) == found) => (again(offset), true),
            None => return None,
        };
        let at = text.offset_to_pos(at).ok()?;
        let shows = shows && match_shown != Some(false);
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

/// Called by [`crate::view::follow`] before it shows `current`: when that is
/// the document searched, reloaded, the session's cursor is found again as
/// the session would have found it, and the record view has ended. A listing
/// or a help made again has its cursor at the start of the line. The
/// character the search began at, also of `moved`, is followed too.
pub(crate) fn took_over_reload(
    session: &mut Session,
    moved: Option<&mut Searched>,
    current: &Current,
) {
    let view = view_state(session);
    let shown = view.active();
    if shown.id() != Some(current.id.as_str()) || shown.revision() == Some(current.revision) {
        return;
    }
    let old = shown.shown.clone();
    view.search.took.record_asked = false;
    let at = view.search.took.at.take();
    let searched = view.search.path == current.path;
    let began = moved.and_then(|moved| moved.origin.as_mut());
    let known = view.search.origin.filter(|_| searched);
    let origin = known.or(began.as_deref().copied());
    if current.is_generated() || (at.is_none() && origin.is_none()) {
        return;
    }
    let Some((old, new)) = old.zip(session.current_plain()) else {
        return;
    };
    let places = ReAnchor::new(&old.text, &new.text, &[], &[]);
    let at = at.map(|at| places.place(at).0);
    let character = origin.map(|origin| origin.character.after(&places));
    let search = &mut view_state(session).search;
    search.took.at = at;
    let known = search.origin.as_mut().filter(|_| searched);
    for origin in known.into_iter().chain(began) {
        origin.character = character.unwrap_or(origin.character);
    }
}

/// Gives back what a search took, if it has just ended where it began and
/// the view shows that place.
pub(crate) fn give_back(session: &mut Session) {
    let ended = session.search_returned();
    let ended = ended.filter(|_| session.search_number().is_none());
    let view = view_state(session);
    if ended != Some(view.search.took.number) {
        return;
    }
    let took = std::mem::take(&mut view.search.took);
    if let Some(record) = took.record {
        view.active_mut().record_again(record);
    } else if took.record_asked {
        // Not where the search began outside a table.
        let _ = view.active_mut().set_record(Some(true));
    }
    let dir = crate::dir_pane::NAME;
    if took.focus {
        view.panes.set_focus(Some(dir));
    }
    let Some((at, location)) = took.at.zip(session.current_location()) else {
        return;
    };
    // A reload may have parted it from where the search began.
    let text = session.current_plain().map(|document| &document.text);
    let pos = text.and_then(|text| text.offset_to_pos(at).ok());
    if pos.is_some_and(|pos| pos.line == location.pos.line) {
        let _ = session.dispatch("nav.update", json!({ "offset": at }));
    }
}

impl ViewState {
    /// Keeps the place shown as the origin of search `number`, which the
    /// prompt has begun at `location`, before the view moves. `at` is the
    /// offset the session's cursor had there, when the prompt changed it.
    pub(crate) fn begin_search(
        &mut self,
        number: Option<u64>,
        location: &Value,
        at: Option<usize>,
    ) {
        let path = location["path"].as_str().map(str::to_owned);
        let pos = serde_json::from_value(location["pos"].clone()).ok();
        let revision = self.active().revision();
        self.search.origin = number
            .zip(path.zip(pos))
            .and_then(|(number, (path, pos))| self.taken_by(number, path, pos, revision));
        self.search.took.at = at;
    }

    /// The offset the session's cursor had, when the prompt had search
    /// `number` begin elsewhere in its line.
    pub(crate) fn search_took_at(&self, number: u64) -> Option<usize> {
        let took = &self.search.took;
        took.at.filter(|_| took.number == number)
    }

    /// The place the search just aborted began at, the offset that the
    /// session, now at `pos`, will have there ([`give_back`]), and the record
    /// view it took. `None` when it has no place in the document shown.
    pub(crate) fn search_began(&self, pos: Pos) -> Option<(Origin, usize, Option<RecordOn>)> {
        let shown = self.active();
        let here = shown.path.as_ref() == Some(&self.search.path);
        let origin = self.search.origin.filter(|_| here)?;
        let took = &self.search.took;
        let at = took.at.zip(shown.text.as_ref());
        let at = at.filter(|(at, text)| text.line_of(*at..*at) == pos.line);
        let at = at.map_or(pos.offset, |(at, _)| at);
        Some((origin, at, took.record.clone()))
    }

    /// The place shown, which the session has at `pos`, to be shown again
    /// ([`Self::show_place_of`]).
    pub(crate) fn place_shown(&mut self, pos: Pos) -> Option<Origin> {
        self.at_place(|view| view.place_taken(pos))
    }

    fn place_taken(&mut self, pos: Pos) -> Option<Origin> {
        let line = self.session_line_now()?;
        let rows = self.active_rows().ok()?;
        let shown = self.active_mut();
        let place = shown.place_to_keep(Some(line))?;
        Some(shown.origin_at(0, place, pos, rows))
    }

    /// Remembers what search `number` takes, which begins at `start` in the
    /// document at `path`, and returns its origin ([`Self::origin_of`]).
    fn taken_by(
        &mut self,
        number: u64,
        path: String,
        start: Pos,
        revision: Option<u64>,
    ) -> Option<Origin> {
        let origin = self.origin_of(number, &path, start, revision);
        // An empty document has no place, but the pane may have the focus.
        let here = self.active().path.as_ref() == Some(&path);
        let focused = self.panes.is_focused(crate::dir_pane::NAME) && !self.dir_current();
        self.search.took = Took {
            number,
            record: origin.and_then(|_| self.active().record_on()),
            record_asked: false,
            focus: here && focused,
            at: None,
        };
        self.search.path = path;
        origin
    }

    /// The place the active view shows as the origin of search `number`,
    /// which begins at `start` in the document at `path`; `None` when the
    /// view is elsewhere. `revision` is the session's: the view may show
    /// the text before a reload still.
    fn origin_of(
        &mut self,
        number: u64,
        path: &str,
        start: Pos,
        revision: Option<u64>,
    ) -> Option<Origin> {
        let line = self.session_line_now()?;
        let rows = self.active_rows().ok()?;
        let shown = self.active_mut();
        let character = shown.position()?.offset;
        // Nor is the cursor on a start that is drawn nowhere (a comma of a CSV
        // file, a blank line without a row): it stands beside it.
        let map = &shown.layout.map;
        let drawn = map
            .to_cell(start.offset)
            .and_then(|cell| map.to_source(cell));
        let beside = line == start.line && drawn != Some(start.offset);
        let character = character.filter(|_| !beside && !shown.is_drawn(shown.cursor));
        let offset = character.unwrap_or(start.offset);
        let here = (line, offset) == (start.line, start.offset);
        if shown.path.as_deref() != Some(path) || (shown.revision() == revision && !here) {
            return None;
        }
        let place = shown.place_to_keep(Some(line))?;
        let at = Pos {
            line,
            offset,
            ..start
        };
        Some(shown.origin_at(number, place, at, rows))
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

    /// [`Self::recount_origin`] when rows changed that are not shown now.
    pub(crate) fn forget_origin_rows(&mut self) {
        if let Some(origin) = &mut self.search.origin {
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
        let origin = self.show_place_of(origin, pos, hscroll, rows);
        if let Some(kept) = &mut self.search.origin {
            *kept = origin;
        }
        origin
    }

    /// [`Self::show_origin`] for any place taken as one.
    pub(crate) fn show_place_of(
        &mut self,
        origin: Origin,
        pos: Pos,
        hscroll: usize,
        rows: usize,
    ) -> Origin {
        let shown = self.active();
        let hscroll = origin.sideways_in(shown, hscroll);
        let kept = origin.sideways_in(shown, origin.hscroll());
        self.lay_out_sideways(hscroll);
        let shown = self.active_mut();
        shown.hscroll = hscroll;
        let Origin {
            place,
            line,
            number,
            ..
        } = origin;
        // It is of this view from now on.
        let place = place.scrolled_to(kept);
        // The place is shown in the mode it was taken in; a mode turned on
        // or off since stays so.
        let (was, is) = (place.has_column(), shown.column.is_some());
        let turned = was != is;
        if turned {
            shown.column = was.then_some(pos.offset);
        }
        let began_in = origin.began_in;
        let origin = if origin.revision == shown.revision() {
            shown.show_again(place, rows);
            if let Some((top, of)) = origin.past_end
                && of == rows
                && shown.counts(&origin)
            {
                shown.show_top(top, rows);
            }
            shown.origin_at(number, place, pos, rows)
        } else {
            let lines = place.line.cast_signed() - line.cast_signed();
            let counted = pos.line.saturating_add_signed(lines);
            let HeldPlace { held, .. } = place;
            let on = held.on_character;
            let was = (place.line, |_: &DocView| origin.character);
            let place = shown.show_reloaded(held, counted, pos, on, was, rows);
            shown.origin_at(number, place, pos, rows)
        };
        if turned && was {
            shown.end_column();
        } else if turned {
            // A record without a value to be on leaves it off.
            let _ = shown.column_on(None);
        }
        Origin { began_in, ..origin }
    }
}

/// What the view had before a search moved the location, to be put on
/// the place the search went to ([`DocView::land`]): its lines counted
/// over the whole document. A search that opens or closes a block changes
/// the rows, and this is taken again then ([`crate::opened`]).
pub(crate) struct Kept {
    typing: bool,
    top: usize,
    /// The sideways scroll; while a line is typed, that before the prompt.
    hscroll: usize,
    cursor: usize,
}

impl Kept {
    /// The sideways scroll the view had.
    pub(crate) fn hscroll(&self) -> usize {
        self.hscroll
    }

    /// Has the view keep `top` when the match is on the screen from there.
    pub(crate) fn keep_top(&mut self, top: usize) {
        self.top = top;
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
        let row = self.lines()?.showing(found.line, found.offset);
        Some(row.is_some_and(|row| (self.top..self.top + rows).contains(&row)))
    }

    /// The offset of the text the cursor is on: the column cursor's
    /// character, else the one the cursor was placed at (a match) or the
    /// start of its row.
    pub(crate) fn text_at_cursor(&self) -> Option<usize> {
        let row = self.line_source(self.cursor)?;
        let on = self.column_place().map(|place| place.offset);
        Some(on.or(self.placed_in_row()).unwrap_or(row.bytes.start))
    }

    /// Whether the cursor's row draws the character [`Self::text_at_cursor`]
    /// says; a blank row draws none.
    pub(crate) fn draws_text_at_cursor(&self) -> bool {
        let at = self.text_at_cursor();
        self.places(self.cursor).any(|unit| Some(unit.offset) == at)
    }

    /// The source from the top row to the cursor's.
    fn source_shown(&self) -> Option<Range<usize>> {
        self.source_of(self.top..self.cursor + 1)
    }

    /// The origin of search `number` with `place` shown as the view stands,
    /// in `rows` rows, which the session has at `pos`.
    fn origin_at(&mut self, number: u64, place: HeldPlace, pos: Pos, rows: usize) -> Origin {
        let top = self.global_top();
        let last = self
            .lines_upto(top.saturating_add(rows))
            .saturating_sub(rows);
        Origin {
            place,
            line: pos.line,
            offset: pos.offset,
            revision: self.revision(),
            began_in: self.revision(),
            row: self.global_cursor(),
            shape: Some(self.shape()),
            brought: self.waiting.brought(),
            top,
            past_end: (top > last).then_some((top, rows)),
            number,
            character: Character::At(pos.offset),
        }
    }

    /// Where the search that moved the location began, and the sideways
    /// scroll to show it with, when the view may have to be put back there:
    /// when the search is `back` at it, and in the cursor mode for a match
    /// being typed, which is gone to from there when the rows have changed
    /// since ([`Self::counts`]). The scroll is the view's own: the one the
    /// session has kept with the location may be of the other view.
    pub(crate) fn search_origin(
        &self,
        moved: Option<Searched>,
        back: bool,
    ) -> Option<(Origin, usize)> {
        let moved = moved?;
        let origin = moved.origin?;
        if back {
            return Some((origin, origin.hscroll()));
        }
        self.column?;
        Some((origin, moved.typed_from(self)?))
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
        self.has_rows_of(origin) && origin.shape == Some(self.shape())
    }

    /// [`Self::counts`] for a layout with the blocks open that `opened` is
    /// the mark of ([`crate::opened`]).
    pub(crate) fn counts_with(&self, origin: &Origin, opened: u64) -> bool {
        let was = origin.shape.map(|shape| (shape, shape.with_opened(opened)));
        let now = self.shape().with_opened(opened);
        self.has_rows_of(origin)
            && was.is_some_and(|(was, with)| with == now && was.opened() == opened)
    }

    /// Whether the rows are those that `origin` is counted in, but for its shape.
    fn has_rows_of(&self, origin: &Origin) -> bool {
        origin.revision == self.revision() && origin.brought == self.waiting.brought()
    }

    /// What to keep of this view for a search that moved the location,
    /// if the cursor mode is on: its column and selection are kept.
    pub(crate) fn keep_for_search(&self, moved: Option<Searched>) -> Option<Kept> {
        let moved = moved?;
        let Searched { typing, origin } = moved;
        self.column?;
        let row = origin
            .filter(|_| typing)
            .map_or(self.global_cursor(), |origin| origin.row);
        Some(Kept {
            typing,
            top: self.global_top(),
            hscroll: moved.typed_from(self).unwrap_or(self.hscroll),
            cursor: row,
        })
    }

    /// Puts the column cursor where the search left it, after the view
    /// was shown at the new location (`line` and `col`, with `restored`
    /// when it is one that was kept with its view: where a search began
    /// whose [`Origin`] the view does not have): there, unless it is a match
    /// of a line still being typed, when the cursor is where it was. A match
    /// on the screen that was shown keeps the top. Returns the sideways scroll
    /// the view should end with; `hscroll` is the location's.
    pub(crate) fn land(
        &mut self,
        kept: Kept,
        hscroll: usize,
        (line, col): (usize, usize),
        restored: bool,
        rows: usize,
    ) -> usize {
        let landing = restored || !kept.typing;
        let match_row = self.global_cursor();
        let mut top = self.global_top();
        let cursor = if landing {
            self.place_column(line, col);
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
