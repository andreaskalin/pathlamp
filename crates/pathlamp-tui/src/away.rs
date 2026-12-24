//! The place left for the directory pane or for the help, and the way
//! back to it.
//!
//! Both are another document made current, a jump, and the way back is
//! a jump too: `nav.goto` when the pane lets go of the focus
//! ([`crate::dir_pane::leave`]), `nav.back` from the help. The location
//! has the rows of the place ([`crate::place`]), which hold on a screen
//! like the one left; but the reader only looked aside, and comes back to
//! the same text over a resize, a new layout or a reload meanwhile too.
//! That place is one of [`crate::held`]:
//!
//! * the document area keeps its file while the directory pane shows the
//!   listing, so its view still stands on the place, over every new layout
//!   meanwhile, and the way back leaves it alone;
//! * the help takes the file's place in the area: the [`HeldPlace`] is
//!   put aside with the text it was counted in
//!   ([`ViewState::put_aside`]) and shown again in the layout of the way
//!   back.
//!
//! The place is of one entry of the history ([`Left`]), the one that has
//! the location left. Coming back is being at that entry, at that
//! location. Any other location is a jump and is shown as one; and the
//! place ends as soon as the view shows a document in the area again,
//! whether it was used or not, so it cannot come back later.

use pathlamp_core::{Edition, Session};
use serde_json::{Value, json};

use crate::held::HeldPlace;
use crate::selection::Source;
use crate::view::{Position, ViewState, view_state};

/// What the view knows of where the reader looks aside from.
#[derive(Default)]
pub(crate) struct Away {
    /// The session's location when the view last followed it or told it
    /// of a motion.
    known: Option<Value>,
    /// Whether the document last followed was the help or the directory
    /// pane's listing.
    pub(crate) aside: bool,
    /// The place to come back to.
    pub(crate) left: Option<Left>,
}

/// The place in the document area that was left.
pub(crate) struct Left {
    /// The history entry of the location left, and that location.
    index: u64,
    location: Value,
    /// The edition of the file the area showed.
    edition: Option<Edition>,
    /// The source line the session had the cursor on, in the text shown.
    pub(crate) line: usize,
    /// Where the view was, as it told the session.
    position: Position,
    /// Whether the cursor mode was on: the session has the cursor on its
    /// character.
    pub(crate) in_cursor_mode: bool,
    /// The place and the text it is counted in, once another document is
    /// shown in the area; `None` while the area still stands there.
    pub(crate) kept: Option<(HeldPlace, Source)>,
}

impl Left {
    /// Whether the view of the place, at `now`, was moved since. The
    /// column cursor goes when the document loses the keys: no motion.
    fn moved(&self, now: Position) -> bool {
        let Position {
            line,
            offset,
            hscroll,
            ..
        } = self.position;
        (line, hscroll) != (now.line, now.hscroll) || (now.offset.is_some() && now.offset != offset)
    }

    /// The position the session was told of, to be compared with `now`,
    /// the view's: they differ when the view was moved or shows another
    /// top line, and when the line of the column cursor, gone since, is
    /// not the one the cursor's row says (a table's divider).
    pub(crate) fn told(&self, now: Position) -> Position {
        let mut told = self.position;
        if !self.moved(now) && told.offset != now.offset {
            told.line = self.line;
            told.offset = now.offset;
        }
        told
    }

    /// Whether this is of `edition` of its file. A reload gives another,
    /// also one of the same text, and so does closing and opening it.
    pub(crate) fn is_of(&self, edition: Option<Edition>) -> bool {
        self.edition == edition
    }

    /// Whether the session, at `location` of history entry `index` in
    /// `edition` of the file, is back where this was left. In another
    /// edition the session has found the location again itself, which
    /// alters it (its anchor) also when it is the same place. `once` says
    /// that the location moved only once since the view last followed: a
    /// location with no view in it is also what a jump to its line would
    /// leave.
    pub(crate) fn is_at(
        &self,
        index: u64,
        location: &Value,
        edition: Option<Edition>,
        once: bool,
    ) -> bool {
        index == self.index
            && (once || !location["view"].is_null())
            && if self.is_of(edition) {
                *location == self.location
            } else {
                location["path"] == self.location["path"]
            }
    }
}

impl Away {
    /// Remembers `known` as the location the view and the session agree on.
    pub(crate) fn agree(&mut self, known: Value) {
        self.known = Some(known);
    }

    /// Finds the entry of the place left again in `list`, what
    /// `nav.history` returned, after entries were removed: it has the
    /// location left, or, when a reload has altered that, one in the
    /// same file, and no higher number than it had.
    pub(crate) fn renumber(&mut self, list: &Value) {
        let Some(left) = &mut self.left else {
            return;
        };
        let last = |is: &dyn Fn(&Value) -> bool| {
            (0..=left.index).rev().find(|&index| is(entry(list, index)))
        };
        left.index = last(&|location| *location == left.location)
            .or_else(|| last(&|location| location["path"] == left.location["path"]))
            .unwrap_or(left.index);
    }
}

/// The session's current location, as `nav.history` lists it.
pub(crate) fn location(session: &Session) -> Value {
    json!(session.current_location())
}

/// Remembers that the view and the session agree on the place.
pub(crate) fn agree(session: &mut Session) {
    let known = location(session);
    view_state(session).away.agree(known);
}

/// Called by [`crate::view::follow`] when the help or a directory was
/// made current: takes the place in the area as the one to come back to,
/// unless the reader was aside already. `last` is the history entry the
/// view last followed the session to. There is none when the view or the
/// session moved since they agreed: the location left is then not what
/// the area shows. A script that told another place on the lines shown
/// moved neither. `once` as in [`Left::is_at`].
pub(crate) fn depart(session: &mut Session, last: Option<u64>, once: bool) {
    let Ok(list) = session.dispatch("nav.history", json!({})) else {
        return;
    };
    let view = view_state(session);
    // A jump may have merged the entry with the one before it, or dropped
    // the oldest of a full history.
    let find = |is: &dyn Fn(&Value) -> bool, from: [Option<u64>; 2]| {
        let mut from = from.into_iter().flatten();
        from.find(|&index| is(entry(&list, index)))
    };
    if let Some(left) = &mut view.away.left {
        let near = [Some(left.index), left.index.checked_sub(1)];
        left.index = find(&|location| *location == left.location, near).unwrap_or(left.index);
        return;
    }
    if view.away.aside {
        return;
    }
    let Some((known, position)) = view.away.known.clone().zip(view.area().position()) else {
        return;
    };
    // The cursor mode ends here, and the panes may have made another layout:
    // neither is a motion.
    let ended = position.without_character();
    let stands = view.reported.is_some_and(|told| told.same_place(ended));
    if !stands || (!once && known["view"].is_null()) {
        return;
    }
    let before = list["index"].as_u64().and_then(|now| now.checked_sub(1));
    let is_left = |location: &Value| {
        let told = location["path"] == known["path"] && view.is_told(ended, location);
        told || *location == known
    };
    view.away.left = find(&is_left, [last, before]).map(|index| Left {
        index,
        location: entry(&list, index).clone(),
        edition: view.area().edition(),
        line: view.session_line,
        position,
        in_cursor_mode: position.offset.is_some(),
        kept: None,
    });
}

/// The location of entry `index` of what `nav.history` returned; null
/// when there is none.
fn entry(list: &Value, index: u64) -> &Value {
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    &list["entries"][index]["location"]
}

/// Where the area's file is gone back to when the directory pane lets go
/// of the focus ([`crate::dir_pane::leave`]).
pub(crate) struct Return {
    /// The line the place is counted from in the text the area shows.
    line: usize,
    position: Position,
    /// What the session is told, and the column of its place in the line
    /// that was left, while the area is on the line. No offset: a file that
    /// was closed is opened anew by the way back, and may have changed.
    pub(crate) told: Position,
    pub(crate) col: Option<usize>,
    in_cursor_mode: bool,
}

impl ViewState {
    /// Where to go back to for the area at `position`, with `list` what
    /// `nav.history` returned: the place the session had there, which it has
    /// found again itself when the file was reloaded meanwhile, unless the
    /// area is on another line since.
    pub(crate) fn way_back(&self, position: Position, list: &Value) -> Return {
        let character = position.offset.zip(self.area().text.as_ref());
        let character = character.map(|(at, text)| text.line_col(at));
        let line = character.map_or(position.line, |(line, _)| line);
        let way = Return {
            line,
            position,
            told: Position {
                line,
                ..position.without_character()
            },
            col: character.map(|(_, col)| col),
            in_cursor_mode: false,
        };
        // It stays until the way is gone ([`Self::went_back`]).
        let left = self.away.left.as_ref();
        let now = position.without_character();
        let stands = |left: &&Left| left.kept.is_none() && left.position.same_place(now);
        let Some(left) = left.filter(stands) else {
            return way;
        };
        let found = entry(list, left.index);
        let number = |value: &Value| value.as_u64().and_then(|n| usize::try_from(n).ok());
        let line = number(&found["pos"]["line"]).filter(|_| found["path"] == left.location["path"]);
        let Some(line) = line else {
            return way;
        };
        let mut rows = position.rows;
        if *found != left.location {
            // The area's top line is counted in the text before the reload.
            rows.top_line = number(&found["view"]["top_line"]).unwrap_or(line);
        }
        Return {
            line: left.line,
            told: Position {
                line,
                rows,
                ..way.told
            },
            col: number(&found["pos"]["col"]),
            in_cursor_mode: left.in_cursor_mode,
            ..way
        }
    }

    /// Takes `way` as gone: the session is at `location`, entry `index`
    /// of the history, and the area stands on the place still.
    pub(crate) fn went_back(&mut self, way: &Return, index: u64, location: Value) {
        self.away.left = Some(Left {
            index,
            location,
            edition: self.area().edition(),
            line: way.line,
            position: way.position,
            in_cursor_mode: way.in_cursor_mode,
            kept: None,
        });
    }

    /// Puts the place aside before the area shows the help.
    pub(crate) fn put_aside(&mut self) {
        let Some(mut left) = self.away.left.take() else {
            return;
        };
        if left.kept.is_none() {
            let rows = self.doc_rows().unwrap_or(0);
            let area = self.area_mut();
            if area.position().is_none_or(|now| left.moved(now)) {
                return;
            }
            let shown = area.leaves(left.line, rows);
            let place = area.place_to_keep(Some(left.line)).map(|place| {
                let at = left.location["pos"]["offset"].as_u64();
                let at = at.and_then(|at| usize::try_from(at).ok());
                match shown.zip(at) {
                    Some((shown, at)) => place.left_on((left.line, at), shown),
                    None => place,
                }
            });
            left.kept = place.zip(area.text.take());
        }
        self.away.left = Some(left);
    }
}
