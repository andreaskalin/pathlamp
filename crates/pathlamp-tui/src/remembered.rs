//! The place the wheel took the screen from (`view.scroll` with
//! `keep_selection`).
//!
//! The view's own cursor is always on the screen, whatever scrolls it. With
//! something selected the reader's place is another: the cursor of the cursor
//! mode, or outside it the free end of the selection. The first such scroll
//! remembers that place, in the text, and from then on the view is as one
//! without a selection: what lays it out anew keeps the text on the screen
//! ([`crate::held`]) and carries the place along.
//!
//! * **While it is remembered** the selection covers what it did
//!   ([`DocView::free_is_remembered`]). In the cursor mode the place is what
//!   the session, the status line and `view.cursor` are told ([`Told`]), and
//!   where the cursor is drawn.
//! * **A motion, or a command that changes the selection, goes back first**
//!   ([`ViewState::go_back`]), as a jump there would: it costs what that does,
//!   however far the wheel went. So does a jump of the session
//!   ([`crate::view::follow`]).
//! * **A click and a drag say themselves where the cursor goes**: the place is
//!   forgotten, and the text stays ([`DocView::forget_place`]).

use std::sync::Arc;

use pathlamp_core::{Document, Edition};

use crate::column::Place;
use crate::held::{Anchor, Character, HeldPlace};
use crate::view::{DocView, Position, ViewState};

/// See the module documentation.
#[derive(Clone)]
pub(crate) enum Remembered {
    /// The cursor of the cursor mode.
    Cursor(HeldPlace, Told),
    /// The free end of a selection made outside the mode, which has it.
    End,
}

/// What is told of a remembered cursor.
#[derive(Clone)]
pub(crate) struct Told {
    pub(crate) position: Position,
    pub(crate) outline: Option<(usize, usize)>,
    pub(crate) place: Place,
    /// Whether it is on a spacer row.
    pub(crate) spacer: bool,
    /// Whether it was the free end of the selection, which is then where a new
    /// layout has it when the view goes back.
    is_free_end: bool,
}

/// The screen the wheel went to, while the view is on the remembered cursor
/// to follow the session.
pub(crate) struct Screen {
    id: Option<String>,
    edition: Option<Edition>,
    document: Option<Arc<Document>>,
    place: HeldPlace,
}

impl DocView {
    /// What is told of the cursor of the mode, when it is remembered.
    pub(crate) fn told(&self) -> Option<&Told> {
        match self.remembered.as_ref()? {
            Remembered::Cursor(_, told) => Some(told),
            Remembered::End => None,
        }
    }

    /// Whether the cursor mode is on, its cursor on the screen or remembered.
    pub(crate) fn in_cursor_mode(&self) -> bool {
        self.column.is_some() || self.told().is_some()
    }

    /// Whether the wheel leaves the place of the reader: something is
    /// selected, or the wheel has left the place before and a reload has
    /// ended the selection.
    pub(crate) fn wheel_leaves(&self) -> bool {
        self.selection.is_some() || self.told().is_some()
    }

    /// Whether the selection's free end is where it was put, wherever the
    /// view's own cursor goes.
    pub(crate) fn free_is_remembered(&self) -> bool {
        self.remembered.is_some()
    }

    /// The layout line the cursor is drawn on: that of the remembered one,
    /// `None` while the window does not hold it.
    pub(crate) fn cursor_line_drawn(&self) -> Option<usize> {
        let Some(Remembered::Cursor(place, told)) = &self.remembered else {
            return Some(self.cursor);
        };
        let offset = told.place.offset;
        let row = self
            .holds_offset(offset)
            .then(|| self.row_of(offset, told.spacer))??;
        let row = self.row_in_drawing(self.base + row, place.held.drawn);
        Some(row - self.base)
    }

    /// The view on the remembered cursor, on the row of the screen it had, and
    /// the selection's free end with it.
    fn show_remembered(&mut self, place: HeldPlace, told: &Told, rows: usize) {
        self.show_again(place, rows);
        if told.is_free_end {
            self.free_at_cursor();
        }
        self.park();
    }

    /// Goes back to the remembered place and forgets it. The screen stays when
    /// that is on it, inside the `margin` for one that a scroll goes on from.
    fn go_back(&mut self, rows: usize, margin: usize) {
        let top = self.global_top();
        match self.remembered.take() {
            None => {}
            Some(Remembered::Cursor(place, told)) => {
                self.show_remembered(place, &told, rows);
                let cursor = self.global_cursor();
                let on_screen = (top..top.saturating_add(rows)).contains(&cursor);
                if on_screen && top != self.global_top() {
                    self.held = None;
                    self.place(top, cursor);
                }
            }
            Some(Remembered::End) => {
                let free = self.free_put();
                let Some((free, text)) = free.zip(self.text.as_ref()) else {
                    return;
                };
                let (free, _) = free;
                let line = text.line_col(free).0;
                let cursor = self.locate_holding(line, free);
                self.reveal_at(top, cursor, rows, margin);
                self.park();
            }
        }
    }

    /// Forgets the place: the cursor is where the view's own is, on the
    /// screen, and the selection as it was.
    pub(crate) fn forget_place(&mut self) {
        if let Some(Remembered::Cursor(place, _)) = self.remembered.take() {
            self.column = place.column();
        }
        self.park();
    }
}

impl ViewState {
    /// Remembers the place of the reader in the document area, before the
    /// wheel scrolls from it. Nothing when one is, or nothing is selected.
    pub(crate) fn remember(&mut self) {
        if self.area().remembered.is_some() || !self.area().wheel_leaves() {
            return;
        }
        self.remember_place();
    }

    fn remember_place(&mut self) {
        self.note_screen();
        let line = self.session_line_now();
        let area = self.area_mut();
        area.freeze_free_end();
        let Some(place) = area.column_place() else {
            area.remembered = Some(Remembered::End);
            return;
        };
        let spacer = area.spacer(area.cursor);
        let told = area.position().map(|position| Told {
            position,
            outline: area.outline_place(),
            place,
            spacer,
            is_free_end: area.free_put() == Some((place.offset, spacer)),
        });
        let held = area.place_to_keep(line);
        if let Some((held, told)) = held.zip(told) {
            area.remembered = Some(Remembered::Cursor(held, told));
            area.column = None;
        }
    }

    /// Goes back to the place the wheel left, if one is remembered, before the
    /// cursor moves from it or the selection changes.
    pub(crate) fn go_back(&mut self) {
        let rows = self.doc_rows().unwrap_or(0);
        let margin = self.effective_margin(rows);
        self.area_mut().go_back(rows, margin);
    }

    /// [`Self::go_back`] for a motion, which is of the directory pane while
    /// that has the keys.
    pub(crate) fn go_back_to_move(&mut self) {
        if !self.dir_shown() {
            self.go_back();
        }
    }

    /// What `ask` finds with the view on the remembered cursor of the mode; it
    /// changes nothing that is shown.
    pub(crate) fn at_place<T>(&mut self, ask: impl FnOnce(&mut Self) -> T) -> T {
        let rows = self.doc_rows().unwrap_or(0);
        let area = self.area_mut();
        let place = match &area.remembered {
            Some(Remembered::Cursor(place, _)) => *place,
            // The end of a selection is not where the cursor is.
            _ => return ask(self),
        };
        let remembered = area.remembered.take();
        let (anchor, held): (Anchor, _) = (area.anchor(), area.held);
        area.show_again(place, rows);
        let found = ask(self);
        let area = self.area_mut();
        area.stand(anchor);
        area.held = held;
        area.remembered = remembered;
        found
    }

    /// Puts the view on the remembered cursor, where the session has it, to
    /// follow that. The screen left, to be shown again
    /// ([`Self::show_screen`]) unless the session jumped.
    pub(crate) fn leave_screen(&mut self) -> Option<Screen> {
        let rows = self.doc_rows().ok()?;
        let area = self.area_mut();
        area.told()?;
        let screen = Screen {
            id: area.id().map(str::to_owned),
            edition: area.edition(),
            document: area.document_shown(),
            place: area.place_to_keep(None)?,
        };
        if let Some(Remembered::Cursor(place, told)) = area.remembered.take() {
            area.show_remembered(place, &told, rows);
        }
        Some(screen)
    }

    /// Remembers the cursor again and shows `screen`, also in the text of a
    /// reload, while the mode is on in the same document.
    pub(crate) fn show_screen(&mut self, screen: Screen) {
        let same = self.area().id() == screen.id.as_deref();
        let Ok(rows) = self.doc_rows() else { return };
        if self.dir_shown() || !same || self.area().column.is_none() || self.area().record {
            return;
        }
        self.remember_place();
        let area = self.area_mut();
        let place = screen.place;
        if area.edition() == screen.edition {
            area.show_again(place, rows);
            return;
        }
        let Some((old, new)) = screen.document.zip(area.document_shown()) else {
            return;
        };
        let start = pathlamp_nav::line_start(&old, place.line).offset;
        let (found, _) = pathlamp_nav::re_anchor(&old.text, &new.text, &[], &[], start);
        let Ok(pos) = new.text.offset_to_pos(found) else {
            return;
        };
        let was = (place.line, |_: &DocView| Character::At(pos.offset));
        area.show_reloaded(place.held, pos.line, pos, false, was, rows);
    }
}
