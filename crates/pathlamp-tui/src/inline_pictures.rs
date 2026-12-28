//! The pictures within the lines of a text, each over its cells of its line
//! (`Line::inline`), and which formulas have one.
//!
//! Such a picture is one row high and a word of its line, not a room: it has
//! no blank columns beside it, and its row shows the text round it as well. It
//! goes with the text where that is scrolled sideways, and is cut where the
//! text is: at the frozen columns of a table and at the edges of the document.

use std::ops::Range;

use pathlamp_layout::{DrawnId, Layout, Line};

use crate::Room;
use crate::view::{DocView, ViewState};

/// A picture within a line on the screen, and the columns of the document's
/// text that it is seen in.
pub(crate) type InLine = (Room, Range<u16>);

impl ViewState {
    /// The pictures within the first `rows` rows of the document area, whose
    /// text has `avail` columns.
    pub(crate) fn pictures_in_lines(&self, rows: u16, avail: usize) -> Vec<InLine> {
        let area = self.area();
        let mut found = Vec::new();
        for (y, line) in (0..rows).zip(area.layout.lines.iter().skip(area.top)) {
            if line.inline.is_empty() {
                continue;
            }
            let mut left = 0;
            for shown in area.shown_columns(line, avail) {
                let within = left..left + shown.len();
                left = within.end;
                let first = line
                    .inline
                    .partition_point(|on| on.col + on.width <= shown.start);
                let there = line.inline[first..].iter();
                found.extend(there.take_while(|on| on.col < shown.end).filter_map(|on| {
                    let x = signed(on.col) - signed(shown.start) + signed(within.start);
                    let room = Room {
                        picture: self.picture_of(&on.of)?,
                        x,
                        y: y.into(),
                        cols: u16::try_from(on.width).ok()?,
                        rows: 1,
                    };
                    let edge = |at: usize| u16::try_from(at).unwrap_or(u16::MAX);
                    Some((room, edge(within.start)..edge(within.end)))
                }));
            }
        }
        found
    }
}

fn signed(cells: usize) -> i32 {
    i32::try_from(cells).unwrap_or(i32::MAX)
}

/// The display column of the picture in `line`, line `index` of `layout`, that
/// stands for source `offset`.
fn column_of(layout: &Layout, index: usize, offset: usize) -> Option<usize> {
    let line = layout.lines.get(index)?;
    if line.inline.is_empty() {
        return None;
    }
    let cell = layout.map.to_cell(offset)?;
    let is_there = |at: usize| line.inline.iter().any(|on| on.col == at);
    (cell.line == index && is_there(cell.col)).then_some(cell.col)
}

/// The display column of the picture within a line that stands for source
/// `offset`: every character of a formula is at its first cell.
pub(crate) fn column_at(layout: &Layout, offset: usize) -> Option<usize> {
    column_of(layout, layout.map.to_cell(offset)?.line, offset)
}

/// Whether `line` shows the drawing `id`, as a room or within its text.
fn shows(line: &Line, id: &DrawnId) -> bool {
    let room = line.picture.as_ref().is_some_and(|on| on.of == *id);
    room || line.inline.iter().any(|on| on.of == *id)
}

impl DocView {
    /// Whether layout line `index` shows a picture within it for source
    /// `offset`.
    pub(crate) fn is_in_a_picture(&self, index: usize, offset: usize) -> bool {
        column_of(&self.layout, index, offset).is_some()
    }

    /// Whether the formula `id`, whose source begins at `start`, is laid out
    /// as its picture: one that is too wide for its line, or not one row high,
    /// is its source there, and so it is in a record.
    pub(crate) fn is_laid_out_as_picture(&self, id: &DrawnId, start: usize) -> bool {
        let shown = |layout: &Layout| {
            let line = layout
                .map
                .to_cell(start)
                .map(|cell| &layout.lines[cell.line]);
            line.is_some_and(|line| shows(line, id))
        };
        if self.record_view().is_some() {
            return false;
        }
        if self.holds_offset(start) {
            shown(&self.layout)
        } else {
            self.aside(start, |layout, _| shown(layout))
                .unwrap_or(false)
        }
    }
}
