//! `view.record`: one table row as field and value lines.
//!
//! Like `psql`'s `\x`: while the record view is on and the cursor is
//! in a table, the document area shows the row under the cursor, one
//! field per line with its column's header as the label
//! (`pathlamp_layout::layout_record`), in place of the document. The
//! cursor line keeps moving in the table's own layout, so moving it to
//! another row shows that row's record; out of the table the document
//! shows again, and the record view with it on the next table. The
//! column cursor alone moves in the record (below). Turning it off
//! returns to the table as it was, whichever stage it was laid out in.
//!
//! # The column cursor in a record
//!
//! The column cursor ([`crate::column`]) stands on the record's values
//! only, never on a label, the separator or the padding: a record
//! line's value places are its units after its one `table.border` run
//! ([`value_places`]). In the header's record a label and its value
//! show the same source, so the cursor is looked up among the value
//! places only.
//!
//! * **Where it stands.** The offset kept ([`DocView::column`]) is the
//!   character; the record line the cursor was last moved to
//!   ([`DocView::record_line`]) is its line, on which it stands at the
//!   offset's column, or the nearest value place left of it, or the
//!   first: the sticky column of the motion by rows. An offset the
//!   record does not show (another row is shown since it was put
//!   there) is the record's first value character, and so is a row
//!   step ([`DocView::step_record_row`]).
//! * **Motions** ([`crate::column_motion`]) move over the value places
//!   of the record's lines drawn, from the first, and stop at their
//!   ends: they never change the row shown, nor scroll.
//! * **Turned off**, the record view leaves the cursor on its
//!   character, on the document's layout line that shows it.
//! * **No value character.** A record whose values are all empty has no
//!   value place: the cursor cannot be turned on in it ([`no_value`]),
//!   and one that is on is turned off when such a record is shown
//!   ([`leave_changed`]).
//!
//! # A selection in a record
//!
//! A selection is one source range ([`crate::selection`]), and in the
//! record it covers the record's values only: a label shows the header
//! row's source, so it is never selected, nor is the separator or the
//! padding. It is drawn on the value places whose offset is in the
//! range, and its text is the selected part of each value in the order
//! shown, one per line ([`pieces`]). A selection remembers the record it
//! was made in ([`DocView::record_shown`]): turning the record view on
//! or off, or another row shown, clears it ([`leave_changed`]).

use std::ops::Range;
use std::sync::Arc;

use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::{Layout, LineUnit};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ends::Moved;
use crate::view::{DocView, RecordKey, RecordRow, ViewState, run_width};

#[derive(Deserialize, JsonSchema)]
struct RecordParams {
    /// Whether the record view is on. Omitted: flips it.
    enabled: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct RecordResult {
    /// Whether the record view is on.
    enabled: bool,
    /// The table row the cursor is in, the header row being 0; null when
    /// the cursor is not in a table.
    row: Option<usize>,
}

/// Where a step of `count` table rows from the layout line `cursor`
/// lands: the layout line and the table row it shows (`None` for a
/// line outside a table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stepped {
    pub(crate) line: usize,
    pub(crate) row: Option<usize>,
}

/// What a step of the record view comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Landing {
    /// A line of the lines looked at.
    Line(Stepped),
    /// The first line after them: the walk went off their end with more
    /// of the document beyond, which is what follows the table.
    After,
    /// The line before them: the walk went off their start with more of
    /// the document before, which is what precedes the table.
    Before,
}

/// The step of the record view over `len` layout lines, of which
/// `line(i)` says the block id and the table row it shows (`None` for a
/// line that is no table row). From the cursor's line the step goes to
/// the first line of the row `count` rows on (negative: before),
/// skipping the other lines of the row shown. It walks outward from the
/// cursor, so it costs the lines it steps over. Past the table's last
/// row it goes to the line after the table, before its header to the
/// line before it; the lines may end first (they are a window of the
/// document): then it is [`Landing::After`] or [`Landing::Before`] when
/// `more_after` or `more_before` says the document goes on, else it
/// stays at the first line of the nearest row. `None` when the cursor is
/// not on a table row or `count` is 0.
pub(crate) fn row_step<'a>(
    len: usize,
    line: impl Fn(usize) -> (&'a str, Option<usize>),
    cursor: usize,
    count: i64,
    more_after: bool,
    more_before: bool,
) -> Option<Landing> {
    if count == 0 || cursor >= len {
        return None;
    }
    let (block, row) = line(cursor);
    let mut row = row?;
    let landing = |at: usize| {
        Landing::Line(Stepped {
            line: at,
            row: line(at).1,
        })
    };
    let mut left = count.unsigned_abs();
    if count > 0 {
        // The first line of the latest row reached, if any.
        let mut reached = None;
        for at in cursor + 1..len {
            let (here, shown) = line(at);
            if here != block {
                return Some(landing(at));
            }
            if let Some(shown) = shown.filter(|shown| *shown != row) {
                row = shown;
                reached = Some(at);
                left -= 1;
                if left == 0 {
                    return Some(landing(at));
                }
            }
        }
        if more_after {
            return Some(Landing::After);
        }
        return Some(landing(
            reached.unwrap_or_else(|| first_line(len, &line, cursor)),
        ));
    }
    // Walking up, a row is entered at its last line: `first` is the
    // lowest line of the latest row entered, known when the row ends.
    let mut first = None;
    for at in (0..cursor).rev() {
        let (here, shown) = line(at);
        if here != block {
            return Some(landing(if left > 0 {
                at
            } else {
                first.unwrap_or(at + 1)
            }));
        }
        match shown {
            Some(shown) if shown != row => {
                if left == 0 {
                    return Some(landing(first.unwrap_or(at + 1)));
                }
                row = shown;
                left -= 1;
                first = Some(at);
            }
            Some(_) if first.is_some() => first = Some(at),
            _ => {}
        }
    }
    if left > 0 && more_before {
        return Some(Landing::Before);
    }
    Some(landing(first.unwrap_or(0)))
}

/// The first line of the table row the line `at` shows, walking up.
fn first_line<'a>(
    len: usize,
    line: &impl Fn(usize) -> (&'a str, Option<usize>),
    at: usize,
) -> usize {
    let (block, row) = line(at.min(len.saturating_sub(1)));
    let mut first = at;
    while first > 0 {
        let (here, shown) = line(first - 1);
        if here != block || shown.is_some_and(|shown| Some(shown) != row) {
            break;
        }
        first -= 1;
    }
    first
}

/// The value places of line `index` of the record layout `layout`, in
/// column order: its units at least one cell wide after the line's
/// `table.border` run, which separates the label from the value. A line
/// with no bar (none is drawn without columns) has none.
pub(crate) fn value_places(layout: &Layout, index: usize) -> impl Iterator<Item = LineUnit> + '_ {
    let bar = layout.lines.get(index).and_then(|line| {
        let mut col = 0;
        line.runs.iter().find_map(|run| {
            let at = col;
            col += run_width(run);
            (run.class == "table.border").then_some(at)
        })
    });
    layout
        .map
        .units(index)
        .filter(move |unit| unit.width > 0 && bar.is_some_and(|bar| unit.col > bar))
}

/// The value places of the first `drawn` lines of a record layout, in
/// the order shown, each with its line.
pub(crate) fn record_places(
    layout: &Layout,
    drawn: usize,
) -> impl Iterator<Item = (usize, LineUnit)> + '_ {
    (0..drawn.min(layout.lines.len()))
        .flat_map(move |index| value_places(layout, index).map(move |unit| (index, unit)))
}

/// What a selection of the source `range` yields from a record whose
/// fields' values are `values` (in the order shown, `None` for an empty
/// one): from the first value with a character in the range to the
/// last, the part of each in the range, `None` for an empty value or
/// one with no character in it. Empty when the range has none.
pub(crate) fn pieces(
    values: &[Option<Range<usize>>],
    range: &Range<usize>,
) -> Vec<Option<Range<usize>>> {
    let part = |value: &Option<Range<usize>>| {
        let value = value.as_ref()?;
        let (start, end) = (value.start.max(range.start), value.end.min(range.end));
        (start < end).then_some(start..end)
    };
    let parts: Vec<_> = values.iter().map(part).collect();
    let first = parts.iter().position(Option::is_some);
    let last = parts.iter().rposition(Option::is_some);
    match first.zip(last) {
        Some((first, last)) => parts[first..=last].to_vec(),
        None => Vec::new(),
    }
}

/// The error for the column cursor turned on in a record that has no
/// value character.
pub(crate) fn no_value() -> Error {
    Error::nothing_to_do(
        "view.no_value",
        "the row has no value for the column cursor to stand on",
    )
}

/// The first value place of a record layout and its line.
fn first_value(layout: &Layout) -> Option<(usize, LineUnit)> {
    (0..layout.lines.len()).find_map(|index| Some((index, value_places(layout, index).next()?)))
}

/// The record the column cursor stands in: what it is laid out for,
/// its layout, and the record line and the value place of the cursor.
pub(crate) struct InRecord {
    pub(crate) key: RecordKey,
    pub(crate) record: Arc<RecordRow>,
    pub(crate) line: usize,
    pub(crate) unit: LineUnit,
    /// Whether the offset kept is a value place of this record.
    shown: bool,
}

/// The record view as it was on, to be turned on again on the same row.
#[derive(Clone)]
pub(crate) struct RecordOn {
    /// The revision of the document it was in.
    revision: Option<u64>,
    column: Option<usize>,
    line: Option<(RecordKey, usize)>,
    /// The character the column cursor was drawn on: it is off `column` on
    /// a line that is shorter.
    drawn: Option<usize>,
}

impl DocView {
    /// The record view as it is on, `None` when it is off.
    pub(crate) fn record_on(&self) -> Option<RecordOn> {
        self.record.then(|| RecordOn {
            revision: self.revision(),
            column: self.column,
            line: self.record_line.clone(),
            drawn: self.column_place().map(|place| place.offset),
        })
    }

    /// Turns the record view on as it was, the view being on its row, with
    /// the column cursor on its character while the cursor mode is on. Not
    /// after a reload, which ends a record view.
    pub(crate) fn record_again(&mut self, on: RecordOn) {
        if on.revision != self.revision() {
            return;
        }
        self.standing_through(|view| {
            view.record = true;
            // The lines are counted in a record of the same size.
            let counts = view.record_key().as_ref() == on.line.as_ref().map(|(key, _)| key);
            let column = if counts { on.column } else { on.drawn };
            view.record_line = on.line.filter(|_| counts);
            view.column = view.column.and(column.or(view.column));
        });
    }

    /// The line of the record view the column cursor was last moved to.
    pub(crate) fn line_in_record(&self) -> Option<usize> {
        let (_, line) = self.record_line.as_ref().filter(|_| self.record)?;
        Some(*line)
    }

    /// The table (its block id) and the row of the record shown in place
    /// of the document; `None` while no record is shown.
    pub(crate) fn record_shown(&self) -> Option<(String, usize)> {
        self.record_view()?;
        let (block, row, ..) = self.record_key()?;
        Some((block, row))
    }

    /// Whether a record is shown in place of the document that has no
    /// value character, so no place for the column cursor.
    pub(crate) fn record_without_value(&self) -> bool {
        self.record_view()
            .is_some_and(|record| first_value(&record.layout).is_none())
    }

    /// Where the column cursor stands in the record shown (see the module
    /// docs); `None` while it is off, while no record is shown in place
    /// of the document, and in a record that has no value place.
    pub(crate) fn in_record(&self) -> Option<InRecord> {
        let offset = self.column?;
        let record = self.record_view()?;
        let key = self.record_key()?;
        let layout = &record.layout;
        let holder = (0..layout.lines.len()).find_map(|index| {
            let unit = value_places(layout, index).find(|unit| unit.offset == offset)?;
            Some((index, unit))
        });
        let Some((at, unit)) = holder else {
            let (line, unit) = first_value(layout)?;
            return Some(InRecord {
                key,
                record,
                line,
                unit,
                shown: false,
            });
        };
        let line = self
            .record_line
            .as_ref()
            .filter(|(of, _)| *of == key)
            .map(|(_, line)| *line)
            .filter(|&line| value_places(layout, line).next().is_some())
            .unwrap_or(at);
        let mut places = value_places(layout, line);
        let first = places.next()?;
        let unit = places
            .take_while(|place| place.col <= unit.col)
            .last()
            .unwrap_or(first);
        Some(InRecord {
            key,
            record,
            line,
            unit,
            shown: true,
        })
    }

    /// [`DocView::in_record`], the offset kept made the record's first
    /// value character when the record does not show it, as a motion
    /// starts from.
    pub(crate) fn settle_in_record(&mut self) -> Option<InRecord> {
        let found = self.in_record()?;
        if !found.shown {
            self.column = Some(found.unit.offset);
            self.record_line = Some((found.key.clone(), found.line));
        }
        Some(found)
    }

    /// Puts the column cursor on the first value character of the record
    /// shown. Whether there is one.
    pub(crate) fn column_to_first_value(&mut self) -> bool {
        let Some((record, key)) = self.record_view().zip(self.record_key()) else {
            return false;
        };
        let Some((line, unit)) = first_value(&record.layout) else {
            return false;
        };
        self.column = Some(unit.offset);
        self.record_line = Some((key, line));
        true
    }

    /// Turns the record view off with the column cursor on its character,
    /// on the layout line of the document that shows it.
    pub(crate) fn record_off_keeping_column(&mut self) {
        let place = self
            .in_record()
            .and_then(|_| self.column_place())
            .filter(|place| place.drawn);
        self.record = false;
        self.record_line = None;
        if let Some(place) = place {
            self.place_column(place.line, place.col);
        }
    }
}

/// Clears the selection of the document area when the record it was
/// made in is not the one shown: the record view was turned on or off,
/// or another row is shown. In a record shown that has no value
/// character it turns the column cursor off and clears the selection.
/// Run after every command, so that no selection stays on text no
/// longer shown.
/// [`leaves_changed`] says whether it would do anything.
pub(crate) fn leave_changed(session: &mut pathlamp_core::Session) {
    let view = session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)");
    let area = view.area_mut();
    if area.record_without_value() {
        area.leave_cursor_mode();
        return;
    }
    if selection_of_another(area) {
        area.selection = None;
    }
}

/// Whether [`leave_changed`] has something to leave in `view`.
pub(crate) fn leaves_changed(view: &ViewState) -> bool {
    let area = view.area();
    let mode = area.column.is_some() || area.selection.is_some();
    mode && (area.record_without_value() || selection_of_another(area))
}

/// Whether the selection was made in another record than the one shown.
fn selection_of_another(area: &DocView) -> bool {
    let made_in = area.selection.as_ref().map(|selection| selection.made_in());
    made_in.is_some_and(|made_in| made_in != area.record_shown().as_ref())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const T: &str = "table";

    /// The step over a slice of lines that is the whole document.
    fn row_step(lines: &[(&str, Option<usize>)], cursor: usize, count: i64) -> Option<Stepped> {
        match super::row_step(lines.len(), |i| lines[i], cursor, count, false, false)? {
            Landing::Line(stepped) => Some(stepped),
            other => panic!("the whole document has nothing beyond: {other:?}"),
        }
    }

    /// A page: a paragraph line, a table of the given row heights (the
    /// header's divider is one more line of row 0), a paragraph line.
    fn page(heights: &[usize], divider: bool) -> Vec<(&'static str, Option<usize>)> {
        let mut lines = vec![("p", None)];
        for (row, height) in heights.iter().enumerate() {
            for _ in 0..*height {
                lines.push((T, Some(row)));
            }
            if row == 0 && divider {
                lines.push((T, Some(0)));
            }
        }
        lines.push(("q", None));
        lines
    }

    fn at(line: usize, row: usize) -> Option<Stepped> {
        Some(Stepped {
            line,
            row: Some(row),
        })
    }

    #[test]
    fn pieces_run_from_the_first_value_touched_to_the_last() {
        let values = [Some(2..7), None, Some(10..19), Some(22..24)];
        assert_eq!(pieces(&values, &(4..12)), [Some(4..7), None, Some(10..12)]);
        assert_eq!(pieces(&values, &(0..30)).len(), 4);
        assert_eq!(pieces(&values, &(10..11)), [Some(10..11)]);
        assert_eq!(pieces(&values, &(7..10)), []);
        assert_eq!(
            pieces(&values, &(19..23)),
            [Some(22..23)],
            "a value the range only touches at its end has nothing in it"
        );
    }

    #[test]
    fn from_the_header_one_step_skips_the_divider() {
        let lines = page(&[1, 1, 1], true);
        // p, header, divider, row 1, row 2, q
        assert_eq!(row_step(&lines, 1, 1), at(3, 1));
        assert_eq!(row_step(&lines, 2, 1), at(3, 1));
        assert_eq!(row_step(&lines, 3, 1), at(4, 2));
    }

    #[test]
    fn a_tall_row_takes_one_step_down_and_one_up() {
        let lines = page(&[3, 3, 3], true);
        // p, header 1-3, divider 4, row 1 5-7, row 2 8-10, q 11
        assert_eq!(row_step(&lines, 1, 1), at(5, 1));
        assert_eq!(row_step(&lines, 6, 1), at(8, 2));
        assert_eq!(row_step(&lines, 7, 1), at(8, 2));
        assert_eq!(row_step(&lines, 9, -1), at(5, 1));
        assert_eq!(row_step(&lines, 5, -1), at(1, 0));
    }

    #[test]
    fn a_count_steps_that_many_rows() {
        let lines = page(&[1, 1, 1, 1, 1], true);
        assert_eq!(row_step(&lines, 1, 3), at(5, 3));
        assert_eq!(row_step(&lines, 6, -3), at(3, 1));
        assert_eq!(row_step(&lines, 6, -4), at(1, 0));
    }

    #[test]
    fn past_the_last_row_goes_to_the_line_after_the_table() {
        let lines = page(&[1, 2, 2], true);
        let after = lines.len() - 1;
        let last = Stepped {
            line: after,
            row: None,
        };
        assert_eq!(row_step(&lines, 5, 1), Some(last));
        assert_eq!(row_step(&lines, 4, 5), Some(last));
    }

    #[test]
    fn before_the_header_goes_to_the_line_before_the_table() {
        let lines = page(&[1, 1], true);
        let before = Some(Stepped { line: 0, row: None });
        assert_eq!(row_step(&lines, 1, -1), before);
        assert_eq!(row_step(&lines, 2, -1), before);
        assert_eq!(row_step(&lines, 3, -4), before);
    }

    #[test]
    fn a_delimited_file_has_no_divider_and_stays_on_its_last_row() {
        // The table is the whole document: nothing after it.
        let lines = vec![(T, Some(0)), (T, Some(1)), (T, Some(1)), (T, Some(2))];
        assert_eq!(row_step(&lines, 0, 1), at(1, 1));
        assert_eq!(row_step(&lines, 1, 1), at(3, 2));
        assert_eq!(row_step(&lines, 3, 1), at(3, 2));
        assert_eq!(row_step(&lines, 0, -1), at(0, 0));
    }

    #[test]
    fn outside_a_table_there_is_no_step() {
        let lines = page(&[1, 1], true);
        assert_eq!(row_step(&lines, 0, 1), None);
        assert_eq!(row_step(&lines, lines.len() - 1, -1), None);
        assert_eq!(row_step(&lines, 99, 1), None);
    }

    #[test]
    fn a_neighbouring_table_is_not_this_table() {
        let lines = vec![
            ("a", Some(0)),
            ("a", Some(1)),
            ("b", Some(0)),
            ("b", Some(1)),
        ];
        assert_eq!(
            row_step(&lines, 1, 1),
            Some(Stepped {
                line: 2,
                row: Some(0)
            })
        );
    }

    /// Lines that end where the window does: the table runs to the end
    /// of them.
    fn window(rows: usize) -> Vec<(&'static str, Option<usize>)> {
        (0..rows).map(|row| (T, Some(row))).collect()
    }

    #[test]
    fn off_the_end_of_the_lines_with_more_document_it_is_the_line_after() {
        let lines = window(10);
        let go = |cursor, count, after, before| {
            super::row_step(lines.len(), |i| lines[i], cursor, count, after, before)
        };
        assert_eq!(go(2, 50, true, false), Some(Landing::After));
        assert_eq!(go(9, 1, true, false), Some(Landing::After));
        assert_eq!(go(7, 50, false, false), at_line(9, 9));
        assert_eq!(go(7, 2, true, false), at_line(9, 9));
        assert_eq!(go(7, 3, true, false), Some(Landing::After));
    }

    #[test]
    fn off_the_start_of_the_lines_with_more_document_it_is_the_line_before() {
        let lines = window(10);
        let go = |cursor, count, after, before| {
            super::row_step(lines.len(), |i| lines[i], cursor, count, after, before)
        };
        assert_eq!(go(7, -50, false, true), Some(Landing::Before));
        assert_eq!(go(0, -1, false, true), Some(Landing::Before));
        assert_eq!(go(3, -3, false, true), at_line(0, 0));
        assert_eq!(go(3, -4, false, true), Some(Landing::Before));
        assert_eq!(go(3, -50, false, false), at_line(0, 0));
    }

    fn at_line(line: usize, row: usize) -> Option<Landing> {
        Some(Landing::Line(Stepped {
            line,
            row: Some(row),
        }))
    }

    #[test]
    fn a_row_taller_than_the_window_still_leaves_the_table_by_one_step() {
        // One row of 500 lines fills the window and the cursor is deep in it.
        let mut lines = vec![(T, Some(0)), (T, Some(0))];
        lines.extend(vec![(T, Some(1)); 500]);
        let go = |cursor, count, after| {
            super::row_step(lines.len(), |i| lines[i], cursor, count, after, false)
        };
        assert_eq!(go(300, 1, true), Some(Landing::After));
        assert_eq!(go(300, 1, false), at_line(2, 1));
    }

    #[test]
    fn the_walk_costs_the_lines_it_steps_over() {
        use std::cell::Cell;
        let lines = window(1_000_000);
        let looked = Cell::new(0usize);
        let counting = |i: usize| {
            looked.set(looked.get() + 1);
            lines[i]
        };
        let stepped = super::row_step(lines.len(), counting, 500_000, 3, true, true);
        assert_eq!(stepped, at_line(500_003, 500_003));
        assert!(looked.get() < 20, "looked at {} lines", looked.get());
        looked.set(0);
        let counting = |i: usize| {
            looked.set(looked.get() + 1);
            lines[i]
        };
        super::row_step(lines.len(), counting, 500_000, -3, true, true);
        assert!(looked.get() < 20, "looked at {} lines", looked.get());
    }

    proptest! {
        #[test]
        fn n_steps_down_then_n_up_return_and_every_step_changes_the_row(
            heights in prop::collection::vec(1usize..5, 2..9),
            divider in any::<bool>(),
            start in any::<prop::sample::Index>(),
            offset in any::<prop::sample::Index>(),
        ) {
            let lines = page(&heights, divider);
            let start_row = start.index(heights.len());
            let first = lines.iter().position(|l| l.1 == Some(start_row)).unwrap();
            let span = lines.iter().filter(|l| l.1 == Some(start_row)).count();
            let mut cursor = first + offset.index(span);
            let room = heights.len() - 1 - start_row;
            for _ in 0..room {
                let before = lines[cursor].1;
                let step = row_step(&lines, cursor, 1).unwrap();
                prop_assert_ne!(step.row, before);
                cursor = step.line;
            }
            for _ in 0..room {
                let before = lines[cursor].1;
                let step = row_step(&lines, cursor, -1).unwrap();
                prop_assert_ne!(step.row, before);
                cursor = step.line;
            }
            prop_assert_eq!(lines[cursor].1, Some(start_row));
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct StepParams {
    /// How many rows, negative for up. Default 1.
    count: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
struct StepResult {
    /// The table row the cursor is on now, the header row being 0;
    /// absent when it is not on a table row.
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<usize>,
    /// The cursor's source line, from 1: the `line` of `view.info`.
    line: usize,
}

/// Registers `view.record` and `view.record_step`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.record",
            Layer::View,
            Stability::Unstable,
            "Turns the record view on or off with `enabled`, or flips it \
             without: the table row under the cursor is shown as one field \
             per line, the column header as its label, instead of the \
             document. Moving the cursor to another row shows that row. \
             The column cursor (`view.column`) stands on the record's \
             values, and on the first of another row shown. Off returns \
             to the table as it was, the column cursor on its character. \
             While it is on, the key context `record` is in effect (under \
             `select` while a selection stands without the column cursor), \
             and a selection (`sel.start`, a mouse drag) stands on the \
             record's values. Turning it on or off, or another row shown, \
             clears a selection. Returns `enabled` and the \
             table `row` (the header is 0). Error 1002 (view.no_table) when \
             turned on with the cursor outside a table, error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: RecordParams| {
            view.client_size()?;
            let rows = view.active_rows()?;
            view.go_back_to_move();
            let shown = view.active_mut();
            let (top, was) = (shown.global_top(), shown.record);
            let row = shown.set_record(p.enabled)?;
            if was && !shown.record && shown.column.is_some() {
                let cursor = shown.global_cursor();
                shown.reveal_at(top, cursor, rows, 0);
            }
            let enabled = shown.record;
            view.search.record_said(enabled);
            Ok::<_, Error>(RecordResult { enabled, row })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "view.record_step",
            Layer::View,
            Stability::Unstable,
            "Moves the cursor `count` rows on (default 1, negative for up) \
             while the record view is on and the cursor is on a table row: \
             to the first layout line of that row, so that the record view \
             shows it, whatever number of layout lines the row and the \
             header's divider take. Past the last row it moves to the first \
             line after the table, before the header to the line before it, \
             and the document is shown. Without the record view, or outside \
             a table, it scrolls `count` layout lines as `view.scroll \
             unit=line` does. Returns the table `row` the cursor is on (the \
             header is 0; absent outside a table) and its source `line`. \
             Error 1006 (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: StepParams| {
            let rows = view.active_rows()?;
            let margin = view.effective_margin(rows);
            let count = p.count.unwrap_or(1);
            view.moved_on(Moved::ByCommand);
            // A step of no rows is none: a scroll of no lines would still
            // bring the cursor inside the margin.
            if count != 0 {
                view.go_back_to_move();
                let shown = view.active_mut();
                if !(shown.record && shown.step_record_row(count, rows, margin)) {
                    crate::motion::scroll_lines(view, count)?;
                }
            }
            Ok::<_, Error>(view.at_place(|view| {
                let shown = view.active();
                StepResult {
                    row: shown.cursor_row(),
                    line: shown.cursor_source_line().unwrap_or(1),
                }
            }))
        },
    )
}
