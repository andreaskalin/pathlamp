//! What ends a selection, and what leaves it: the rules, in one place,
//! and below them those for the choice of a link.
//!
//! Whoever is about to do what the reader did asks [`effect`] first, and
//! does as it answers. The rules:
//!
//! * **A click that only brings the focus back** to the viewer's pane does
//!   nothing else, with a selection or without.
//! * **Any other click ends the selection**, on it or beside it.
//! * **But where the viewer cannot tell the two apart, a click leaves the
//!   selection** and does nothing else: inside tmux, which by its default
//!   passes such a click on and says nothing of the focus, and in a
//!   terminal that has told nothing of the focus since the start.
//! * **Letting go on the cell a drag began on**, after the pointer was
//!   moved, ends what the drag selected, there too: the reader took the
//!   drag back, and the selection from before it is gone already.
//! * **The wheel over the document leaves the selection**, and the place of
//!   the cursor mode's cursor with it: it only scrolls the text
//!   ([`crate::remembered`]).
//!
//! A drag and the second and third click of a multi-click make a new
//! selection and are not asked about. Nor is what is no rule of behaviour:
//! a selection goes with its document.
//!
//! The choice of a link (`view.goto target=link`) ends with every motion,
//! also one that moves nothing, and with every jump, so that
//! `view.follow` never follows a link the reader has left behind. A scroll
//! of the wheel leaves it, and so do a sideways scroll and whatever only
//! asks. `view.clear_link` and `search.clear` end it, and so does a new
//! layout of the text.

use crate::view::ViewState;

/// What the reader did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Did {
    Click {
        /// Its press came with the focus.
        brings_focus: bool,
        /// The pointer was moved between its press and its release.
        dragged: bool,
    },
    /// The wheel was turned over the document.
    Wheel,
}

/// What becomes of the selection, and of what was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    /// The selection ends.
    Ends,
    /// It stays, if there is one, and what was done does what it does.
    Leaves,
    /// It stays, and what was done does nothing at all.
    Nothing,
    /// It stays, as what is marked and where the cursor of its mode is, and
    /// what was done scrolls past it.
    Stays,
}

/// What `did` does to a selection, when there is one (`selected`), in a
/// terminal whose word on the focus can be relied on (`knows_focus`) or not.
pub(crate) fn effect(did: Did, selected: bool, knows_focus: bool) -> Effect {
    match did {
        Did::Wheel if selected => Effect::Stays,
        Did::Wheel => Effect::Leaves,
        Did::Click {
            brings_focus: true,
            dragged: false,
        } => Effect::Nothing,
        Did::Click { .. } if !selected => Effect::Leaves,
        Did::Click { dragged, .. } if knows_focus || dragged => Effect::Ends,
        Did::Click { .. } => Effect::Nothing,
    }
}

/// What moved the view or the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moved {
    /// A motion command: a key, a click, a script.
    ByCommand,
    /// A scroll that leaves what is chosen (`keep_selection`): the wheel.
    ByWheel,
}

/// Whether the choice of a link ends with what `moved`.
fn ends_choice(moved: Moved) -> bool {
    moved == Moved::ByCommand
}

impl ViewState {
    /// Called by what moves: ends the choice of a link if `moved` does.
    pub(crate) fn moved_on(&mut self, moved: Moved) {
        if ends_choice(moved) {
            self.end_choice();
        }
    }

    /// Ends the choice of a link, in the document area and in the
    /// directory pane.
    pub(crate) fn end_choice(&mut self) {
        self.area_mut().focus = None;
        self.dir_mut().focus = None;
    }
}
