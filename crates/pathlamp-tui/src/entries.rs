//! Stepping a list by entry (P105): what `view.scroll unit=line` does in
//! a results document and in a directory, in the document area and in
//! the directory pane alike.
//!
//! An entry is a source line, a top-level block of its own; wrapped, it
//! takes several rows. One press moves the cursor to the next entry's
//! first row, or the previous one's, and scrolls as a step in a text
//! does: not before the cursor is at the scroll margin, and then with
//! the cursor staying on its screen row. It scrolls further where the
//! entry gone to would not show whole.
//!
//! **An entry taller than the screen** is read like text: a press down
//! shows its start and each further one scrolls a row, until its end has
//! shown; the next press is the next entry. Upwards the same from its
//! end. The cursor is on a row of the entry that shows.
//!
//! **A count is that many presses.** They are walked over the rows the
//! height pass has measured, and the view is placed once at the end, so
//! that a press costs no layout; the rows of a tall entry are taken at
//! once.

use std::ops::Range;

use crate::view::DocView;

/// The screen a list is stepped on.
#[derive(Clone, Copy)]
struct Screen {
    /// Its rows, at least 1.
    rows: usize,
    /// The scroll margin, less than half of the rows.
    margin: usize,
}

impl Screen {
    /// The top after a step from `cursor`, on a screen from `top`, onto
    /// the entry of the rows `to`; no further down than `last_top`.
    fn onto(self, top: usize, cursor: usize, to: &Range<usize>, last_top: usize) -> usize {
        let down = to.start > cursor;
        if to.len() > self.rows {
            return if down { to.start } else { to.end - self.rows };
        }
        let row = cursor
            .saturating_sub(top)
            .clamp(self.margin, self.rows - 1 - self.margin);
        let kept = to.start.saturating_sub(row);
        let top = if down {
            top.max(kept.min(last_top))
        } else {
            top.min(kept)
        };
        self.whole(top, to)
    }

    /// `top` moved just far enough to show the rows `entry`, which fit
    /// the screen.
    fn whole(self, top: usize, entry: &Range<usize>) -> usize {
        top.max(entry.end.saturating_sub(self.rows))
            .min(entry.start)
    }
}

impl DocView {
    /// Steps the cursor `count` entries on, back if negative, on a screen
    /// of `rows` rows with the scroll margin `margin`; see the module
    /// documentation. At the last entry and the first it stops.
    pub(crate) fn step_entries(&mut self, count: i64, rows: usize, margin: usize) {
        let screen = Screen {
            rows: rows.max(1),
            margin,
        };
        let down = count > 0;
        let mut left = usize::try_from(count.unsigned_abs()).unwrap_or(usize::MAX);
        let mut cursor = self.global_cursor();
        // With no row for the document the bottom leaves the top below it.
        let mut top = self.global_top().min(cursor);
        if down {
            // A press goes a row on at least: measured in one go.
            self.lines_upto(cursor.saturating_add(left).saturating_add(rows));
        }
        let Some(mut entry) = self.entry_rows(cursor) else {
            return;
        };
        while left > 0 {
            let hidden = if down {
                entry.end.saturating_sub(top + screen.rows)
            } else {
                top.saturating_sub(entry.start)
            };
            if entry.len() > screen.rows && hidden > 0 {
                let by = hidden.min(left);
                (top, cursor) = if down {
                    (top + by, cursor + by)
                } else {
                    (top - by, cursor - by)
                };
                left -= by;
                continue;
            }
            let next = if down {
                self.entry_rows(entry.end)
            } else {
                entry
                    .start
                    .checked_sub(1)
                    .and_then(|row| self.entry_rows(row))
            };
            let Some(next) = next else {
                // The end of the list: only what of its entry is off the
                // screen is brought in.
                if entry.len() <= screen.rows {
                    top = screen.whole(top, &entry);
                }
                if !down {
                    cursor = entry.start;
                }
                break;
            };
            let last_top = self
                .lines_upto(next.end.saturating_add(screen.rows))
                .saturating_sub(screen.rows);
            top = screen.onto(top, cursor, &next, last_top);
            cursor = next.start.max(top);
            entry = next;
            left -= 1;
        }
        self.place(top, cursor);
    }

    /// The global layout lines of the entry that holds global line `row`;
    /// `None` past the end of the document.
    fn entry_rows(&mut self, row: usize) -> Option<Range<usize>> {
        if self.windowed {
            return self.block_rows(row);
        }
        let lines = &self.layout.lines;
        let block = &lines.get(row)?.block;
        let above = lines[..row].iter().rev();
        let below = lines[row..].iter();
        let above = above.take_while(|line| line.block == *block).count();
        let below = below.take_while(|line| line.block == *block).count();
        Some(row - above..row + below)
    }
}
