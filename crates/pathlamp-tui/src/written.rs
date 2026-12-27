//! Markdown shown as it is written (`view.format`).
//!
//! The area then lays out another document than the session's: the same
//! text, a line to a source line ([`pathlamp_core::as_written`]). The one
//! the session has is kept beside it ([`Other`]), and is shown again by
//! the switch back. Whatever has the view show the session's document anew
//! (a reload, links that were found, coming back to it) makes the other
//! from it again ([`crate::view::follow`], [`crate::view::reweave`]). Of
//! the same text only the links are new ([`pathlamp_core::relink`]): found
//! links come after every reload, and making the lines of a large file
//! takes many frames.
//!
//! **The place.** The switch gives other rows than the reader saw, so it is
//! none of the new layouts that [`crate::held`] keeps a place over. The
//! cursor goes to the row that shows its text, or its source line, and in
//! the cursor mode to its character. The text at the top of the screen
//! stays there if the cursor is then on the screen; from the very top of
//! one view it is the very top of the other, whatever that begins with.
//!
//! The way back is to the screen that was left ([`Left`]), while the reader
//! has not moved from where the switch put the view: the rows of the two
//! begin at other places in the text, so a place read off the one and then
//! off the other would creep up a long paragraph. As for a place that is
//! held, a new layout nobody asked for (a drawing that comes) is no move.

use std::sync::Arc;

use pathlamp_core::Document;
use pathlamp_layout::Drawings;

use crate::held::{Anchor, HeldPlace, Shape};
use crate::view::DocView;
use crate::window::Kept;

/// The markdown document of the area in the view it is not shown in now,
/// for the way there: the session's while the area shows it as it is
/// written, and the one made of it while it is rendered. So it is made once
/// for a revision, and the rows of either view are measured once.
pub(crate) struct Other {
    pub(crate) document: Arc<Document>,
    /// Whether the links of the session's have changed since it was made.
    pub(crate) stale: bool,
    /// The drawings it was shown with, and the width they are for.
    pub(crate) drawings: Drawings,
    pub(crate) drawn_for: usize,
    /// What was measured of it, for the same width and options.
    pub(crate) kept: Option<Kept>,
    /// The screen it was left on.
    pub(crate) left: Option<Left>,
}

/// The screen a view was left on by the switch, in rows of its layout.
pub(crate) struct Left {
    stood: Anchor,
    /// What was held there ([`DocView::held`]).
    held: Option<(Anchor, HeldPlace)>,
    /// What the rows were counted in, and how many the screen had.
    shape: Shape,
    rows: usize,
    /// Where in the text the top row and the cursor's row began.
    began: (usize, usize),
}

impl Left {
    /// The sideways scroll, to lay the view out with.
    pub(crate) fn hscroll(&self) -> usize {
        self.stood.hscroll()
    }
}

impl Other {
    /// `document`, which has not been shown.
    pub(crate) fn unseen(document: Arc<Document>) -> Other {
        Other {
            document,
            stale: false,
            drawings: Drawings::default(),
            drawn_for: 0,
            kept: None,
            left: None,
        }
    }
}

/// Text on a source line, by its offset.
#[derive(Clone, Copy)]
struct Text {
    line: usize,
    at: usize,
}

/// Where the reader is, in the text, before the switch.
pub(crate) struct Before {
    cursor: Text,
    /// The line and the column of the cursor mode, while it is on.
    column: Option<(usize, usize)>,
    top: Text,
    very_top: bool,
}

impl DocView {
    /// Where the reader is, to be found by [`DocView::show_switched`];
    /// `None` without a layout.
    pub(crate) fn before_switch(&self) -> Option<Before> {
        let top = self.layout.lines.get(self.top)?.source.start;
        Some(Before {
            cursor: Text {
                line: self.current_line(),
                at: self.text_at_cursor()?,
            },
            column: self.column_place().map(|place| (place.line, place.col)),
            top: Text {
                line: top.line,
                at: top.offset,
            },
            very_top: self.global_top() == 0,
        })
    }

    /// Where in the text the top row and the cursor's row begin.
    fn begins(&self) -> Option<(usize, usize)> {
        let start = |row: usize| Some(self.layout.lines.get(row)?.source.start.offset);
        Some((start(self.top)?, start(self.cursor)?))
    }

    /// The screen of `rows` rows, to be left by the switch.
    pub(crate) fn leaves_by_switch(&self, rows: usize) -> Option<Left> {
        Some(Left {
            stood: self.anchor(),
            held: self.held,
            shape: self.shape(),
            rows,
            began: self.begins()?,
        })
    }

    /// Shows the screen `left` again, if a screen of `rows` rows has the
    /// same rows. Whether it did.
    pub(crate) fn show_left_by_switch(&mut self, left: &Left, rows: usize) -> bool {
        let same = (left.shape, left.rows) == (self.shape(), rows);
        // Links or drawings that came may have moved the rows.
        if !same || !self.stand(left.stood) || self.begins() != Some(left.began) {
            return false;
        }
        self.held = left.held;
        true
    }

    /// Puts the view on the place `before` the switch, in `rows` rows. When
    /// the top cannot stay the cursor is `margin` rows from the edge.
    pub(crate) fn show_switched(&mut self, before: &Before, rows: usize, margin: usize) {
        let cursor = if let Some((line, col)) = before.column {
            self.place_column(line, col);
            self.global_cursor()
        } else {
            self.row_with(before.cursor)
        };
        let fits = |top: usize| (top..top.saturating_add(rows)).contains(&cursor);
        let top = if before.very_top && fits(0) {
            0
        } else {
            let top = self.row_with(before.top);
            let lines = self.lines_upto(top.saturating_add(rows));
            top.min(lines.saturating_sub(rows))
        };
        let margin = if fits(top) { 0 } else { margin };
        self.reveal_at(top, cursor, rows, margin);
        self.placed = Some((self.global_cursor(), before.cursor.at));
    }

    /// The layout line that shows `text`: the one that holds it, when it is
    /// past the start of its line, else the first of the line.
    fn row_with(&mut self, Text { line, at }: Text) -> usize {
        if self
            .offset_in(line, Some(at))
            .is_some_and(|within| within > 0)
        {
            let row = self.locate_holding(line, at);
            if self.row_shows(row - self.base, line) {
                return row;
            }
        }
        self.locate(line)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pathlamp_core::Session;
    use serde_json::json;

    use crate::view::{Size, view_state};

    /// A session that shows `text`, a markdown file, on a client.
    fn showing(text: &str) -> (Session, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        view_state(&mut session).attach(Size {
            width: 40,
            height: 12,
        });
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        crate::view::follow(&mut session);
        (session, dir)
    }

    /// Rows counted in one view say nothing in the other: a table row, a
    /// joined line and a fence have others.
    #[test]
    fn the_two_views_of_a_document_are_of_another_shape() {
        let (mut session, _dir) = showing("one\ntwo\n\n[r]: a.md\n");
        let mut shape = |enabled: bool| {
            session
                .dispatch("view.format", json!({"enabled": enabled}))
                .unwrap();
            view_state(&mut session).area().shape()
        };
        let rendered = shape(true);
        assert_ne!(shape(false), rendered);
        assert_eq!(shape(true), rendered);
    }
    /// The document as it is written is made once, and what was measured of
    /// either view is not measured again: far down a large file that is
    /// most of the switch.
    #[test]
    fn a_second_switch_makes_and_measures_nothing() {
        let text: String = (0..2000).map(|n| format!("item {n}\n\n")).collect();
        let (mut session, _dir) = showing(&text);
        session
            .dispatch("view.goto", json!({"target": "percent", "value": 60}))
            .unwrap();
        let measured = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&measured);
        let area = view_state(&mut session).area_mut();
        area.measure_probe = Some(Arc::new(move |pieces| {
            told.fetch_add(pieces.len(), Ordering::Relaxed);
        }));
        let mut switch = || {
            session.dispatch("view.format", json!({})).unwrap();
            view_state(&mut session).area().document_shown().unwrap()
        };
        let (written, rendered) = (switch(), switch());
        assert!(measured.swap(0, Ordering::Relaxed) > 0, "the premise");
        assert!(Arc::ptr_eq(&switch(), &written));
        assert!(Arc::ptr_eq(&switch(), &rendered));
        assert_eq!(measured.load(Ordering::Relaxed), 0, "pieces measured");
    }
}
