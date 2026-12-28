//! A hit that is off the screen sideways: how far the view scrolls to show
//! it.
//!
//! What a view goes to is a [`Hit`] when a search went there, typed or by a
//! command, or a jump from the results of a project search. The view is first
//! put on the row of the hit with the sideways scroll it had, so a place is
//! laid out once and in rows of the same shape; then it is scrolled if the
//! hit is not seen there ([`ViewState::bring_into_view`]). While a search is
//! typed the scroll it had is that before the prompt, so each letter starts
//! from there.
//!
//! As `less -S` does, a hit that is seen moves nothing, and one that is not
//! is shown whole with columns to its left ([`Columns::scroll_to`]). Lines
//! that wrap show every hit and are not scrolled.

use std::ops::Range;

use pathlamp_core::Session;

use crate::search_mode::Searched;
use crate::view::{Current, DocView, ViewState, run_width, view_state};

/// The part of the columns that is left of the start of a hit scrolled to,
/// one in so many, where the hit leaves them: half the screen, as the
/// `--match-shift` of `less` has it, so that what the hit belongs to is seen
/// on both sides of it.
const LEFT_OF_HIT: usize = 2;

/// The columns that are to be seen from the start of a hit on whose end is not
/// known (a result of a project search): room for a name.
const FROM_START: usize = 16;

/// Where the view goes, in offsets of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hit {
    start: usize,
    /// `None` when only the start is known.
    end: Option<usize>,
}

impl Hit {
    /// The hit that the last move of the session's location went to; `None`
    /// when that was another move. Nothing is searched for.
    pub(crate) fn gone_to(session: &mut Session) -> Option<Hit> {
        let arrived = crate::results::take_arrived(session);
        let trail = session.search_trail();
        if trail.led == Some(session.moved_generation()) {
            let (start, end) = (trail.led_to, Some(trail.led_end));
            return Some(Hit { start, end });
        }
        let location = session.current_location()?;
        let (path, line, col) = arrived?;
        let here = (location.pos.line, location.pos.col) == (line, col) && location.path == path;
        here.then_some(Hit {
            start: location.pos.offset,
            end: None,
        })
    }
}

/// The sideways scroll that the view goes to a hit in `current` with: the one
/// it has, or had before the prompt when the search is being typed. `None`
/// when it shows another document.
pub(crate) fn scrolled_before(
    session: &mut Session,
    moved: Option<Searched>,
    current: Option<&Current>,
) -> Option<usize> {
    let shown = view_state(session).active();
    let same = shown.id().is_some() && shown.id() == current.map(|current| current.id.as_str());
    let typed = moved.and_then(|moved| moved.typed_from(shown));
    typed.or(Some(shown.hscroll)).filter(|_| same)
}

/// The columns of a line that a hit, or a link that `tab` goes to, is in, and
/// those that the view has for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Columns {
    pub(crate) hit: Range<usize>,
    /// The columns of its first character.
    pub(crate) first: usize,
    /// The columns at the start of the line that stay when it scrolls.
    pub(crate) frozen: usize,
    /// All columns that show the line, the frozen ones too.
    pub(crate) avail: usize,
}

impl Columns {
    /// The sideways scroll that shows the hit, from `scroll`: that one when
    /// all of it is seen, or the start of one that is wider than the screen.
    pub(crate) fn scroll_to(&self, scroll: usize) -> usize {
        let room = self.avail.saturating_sub(self.frozen);
        // What is in the frozen columns is seen.
        let start = self.hit.start.max(self.frozen);
        let whole = self.hit.end.saturating_sub(start);
        let seen = |width: usize| {
            width == 0 || (self.frozen + scroll <= start && start + width <= self.avail + scroll)
        };
        let begins_frozen = self.hit.start < self.frozen;
        if seen(whole) || (whole > room && (begins_frozen || seen(self.first))) {
            return scroll;
        }
        let beside = (room / LEFT_OF_HIT).min(room.saturating_sub(whole));
        start - self.frozen - beside.min(start - self.frozen)
    }
}

impl DocView {
    /// Whether `hit` starts on source line `line`.
    pub(crate) fn is_on_line(&self, hit: Hit, line: usize) -> bool {
        let text = self.text.as_ref();
        text.is_some_and(|text| text.line_at(hit.start) == line)
    }

    /// The layout line that `hit` starts on, when the window holds it.
    fn row_of_hit(&self, hit: Hit) -> Option<usize> {
        let line = self.text.as_ref()?.line_at(hit.start);
        self.lines()?
            .showing(line, hit.start)
            .filter(|_| self.holds_offset(hit.start))
    }

    /// Has the row that `hit` starts on among the `rows` shown, when other
    /// lines wrap than did: the cursor is on another row while a search is
    /// typed in the cursor mode.
    fn reveal_row_of(&mut self, hit: Hit, rows: usize) {
        let (top, cursor) = (self.global_top(), self.global_cursor());
        let Some(line) = self.text.as_ref().map(|text| text.line_at(hit.start)) else {
            return;
        };
        let row = self.locate_holding(line, hit.start);
        let top = if (top..top + rows).contains(&row) {
            top
        } else {
            row
        };
        self.settle_at(top, cursor, rows);
    }

    /// The columns of `hit` on its row, one of the `rows` shown; `None` when
    /// the row does not move sideways, so that all of it is seen, or draws
    /// nothing of the hit. Of a hit that goes on in the next row, those on its
    /// first.
    fn columns_of_hit(&self, hit: Hit, rows: usize) -> Option<Columns> {
        let row = self.row_of_hit(hit)?;
        let shown = (self.top..self.top + rows).contains(&row) && !self.is_drawn(row);
        let line = self.layout.lines.get(row).filter(|_| shown)?;
        let avail = self.width.saturating_sub(self.gutter);
        if !self.is_wide(line, avail) {
            return None;
        }
        let map = &self.layout.map;
        let cell = map.to_cell(hit.start).filter(|cell| cell.line == row)?;
        let units = || map.units(row).filter(|unit| unit.width > 0);
        let first = units().find(|unit| unit.col == cell.col)?.width;
        let end = match hit.end {
            Some(end) => units()
                .filter(|unit| (hit.start..end).contains(&unit.offset))
                .map(|unit| unit.col + unit.width)
                .max()
                .unwrap_or(0),
            None => {
                let width: usize = line.runs.iter().map(run_width).sum();
                width.min(cell.col + FROM_START)
            }
        };
        Some(Columns {
            hit: cell.col..end.max(cell.col + first),
            first,
            frozen: self.frozen_width(line, avail),
            avail,
        })
    }
}

impl ViewState {
    /// Scrolls the active view, of `rows` rows, sideways to `hit`, which it
    /// has gone to, if it is not seen.
    pub(crate) fn bring_into_view(&mut self, hit: Hit, rows: usize) {
        // The directory pane fits each name in its row.
        if self.dir_shown() {
            return;
        }
        // Lines that are chopped for the scroll, or wrap again at the left
        // edge, have the hit in other columns: it is looked for there once
        // more.
        for _ in 0..2 {
            let shown = self.active();
            let Some(columns) = shown.columns_of_hit(hit, rows) else {
                return;
            };
            let (scroll, chopped) = (shown.hscroll, shown.chops());
            let to = columns.scroll_to(scroll);
            if to == scroll {
                return;
            }
            self.scroll_sideways(to);
            let shown = self.active_mut();
            // A search leaves the place that was held.
            shown.held = None;
            if shown.chops() == chopped {
                return;
            }
            shown.reveal_row_of(hit, rows);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Columns;

    /// Of a hit in `hit` of a line shown in 40 columns, ten of them frozen.
    fn scroll(hit: std::ops::Range<usize>, scroll: usize) -> usize {
        let columns = Columns {
            hit,
            first: 1,
            frozen: 10,
            avail: 40,
        };
        columns.scroll_to(scroll)
    }

    #[test]
    fn a_hit_that_is_seen_moves_nothing() {
        // The columns 110 to 139 are seen beside the frozen ones.
        for hit in [110..111, 139..140, 110..140, 3..10] {
            assert_eq!(scroll(hit.clone(), 100), 100, "{hit:?}");
        }
        assert_eq!(scroll(12..20, 0), 0);
    }

    #[test]
    fn a_hit_that_is_cut_is_scrolled_to_with_half_the_room_left_of_it() {
        for (hit, from) in [(109..112, 100), (138..141, 100), (500..507, 0)] {
            assert_eq!(scroll(hit.clone(), from), hit.start - 25, "{hit:?}");
        }
        assert_eq!(scroll(20..27, 100), 0, "as far as there is room");
    }

    #[test]
    fn a_long_hit_is_shown_whole_and_a_wider_one_from_its_start() {
        assert_eq!(scroll(200..225, 0), 185);
        assert_eq!(scroll(200..230, 0), 190);
        assert_eq!(scroll(200..231, 0), 190);
    }

    #[test]
    fn a_hit_wider_than_the_screen_whose_start_is_seen_moves_nothing() {
        assert_eq!(scroll(139..200, 100), 100);
        assert_eq!(scroll(5..200, 100), 100, "in the frozen columns");
        assert_eq!(scroll(109..200, 100), 99);
    }

    #[test]
    fn a_hit_that_begins_in_the_frozen_columns_is_shown_to_its_end() {
        assert_eq!(scroll(5..20, 100), 0);
        assert_eq!(scroll(5..20, 0), 0);
    }

    #[test]
    fn a_first_character_that_is_cut_is_not_seen() {
        let columns = Columns {
            hit: 39..90,
            first: 2,
            frozen: 0,
            avail: 40,
        };
        assert_eq!(columns.scroll_to(0), 39);
    }

    #[test]
    fn frozen_columns_that_leave_no_room_are_no_error() {
        let columns = Columns {
            hit: 50..60,
            first: 1,
            frozen: 40,
            avail: 40,
        };
        assert_eq!(columns.scroll_to(0), 10);
    }
}
