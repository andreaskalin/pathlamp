//! What is known of a document's diagrams, formulas and images, with the
//! drawings that were made of it by going through them all.
//!
//! **Kept until it changes.** A client asks at every key, and a document can
//! have thousands of formulas. So its drawings are made once, and all who ask
//! are given the same ones. They depend on
//!
//! * the answers of the jobs, the drawings that were dropped, and the bitmaps
//!   that were, by which the size of a formula or an image stays known but it is
//!   missing;
//! * the rooms, which are of a width, of glyphs, of how text is measured, and
//!   of whether there are pictures;
//! * the ink and the cell that pictures are for, and the height of the area,
//!   which the rooms of images follow;
//! * the image files whose reads hang, which are text meanwhile;
//! * the pictures that a test gives, and whether the caller wants any;
//! * the revision of the document, of which each has a [`Kept`] of its own.
//!
//! Nothing outside this module can change what is known but by
//! [`Kept::change`], which drops the drawings, and by [`Kept::beside`], which
//! is for what is on the way: jobs that are started.

use std::ops::Deref;

use pathlamp_layout::{self as layout, DrawnId};

use super::limit::{Limits, Plan};
use super::{Diagrams, Given, Missing};

/// The diagrams, formulas and images of a document, and the drawings made of them.
pub(super) struct Kept {
    of: Diagrams,
    made: Option<Made>,
}

/// The drawings of a document, and what was found on the way.
pub(super) struct Made {
    /// Whether they are for a caller that wants no pictures.
    text_only: bool,
    drawings: layout::Drawings,
    /// What is not drawn, or has no bitmap.
    pub(super) missing: Missing,
    /// Which diagrams there is room for with this on the screen, once that was
    /// found out. None when all are drawn.
    pub(super) plan: Option<Plan>,
    /// Those of all pictures there are.
    bytes: usize,
    /// Those of all drawings of diagrams.
    drawn_bytes: usize,
}

impl Kept {
    pub(super) fn new(of: Diagrams) -> Kept {
        Kept { of, made: None }
    }

    /// The one way to change anything that the drawings depend on: they are
    /// made anew when they are asked for next.
    pub(super) fn change(&mut self) -> &mut Diagrams {
        self.made = None;
        &mut self.of
    }

    /// The same for what they do not depend on, the jobs under way and the
    /// order of the answers, with the drawings if they are made.
    pub(super) fn beside(&mut self) -> (&mut Diagrams, Option<&Made>) {
        (&mut self.of, self.made.as_ref())
    }

    /// Whether a job draws one of them, or is to be started for what was missing
    /// when the drawings were made last.
    pub(super) fn is_under_way(&self) -> bool {
        let made = self.made.as_ref();
        let to_make = made.is_some_and(|made| match &made.plan {
            Some(plan) => !plan.to_make.is_empty(),
            None => made.missing.has_diagram,
        });
        self.of
            .is_under_way(made.map(|made| &made.missing), to_make)
    }

    /// This is on the screen now: what there is room for may be others.
    pub(super) fn is_seen_at(&mut self, on_screen: &[DrawnId]) {
        if self.of.on_screen != on_screen {
            self.of.on_screen = on_screen.to_vec();
            if let Some(made) = &mut self.made {
                made.plan = None;
            }
        }
    }

    /// Drops the drawings of diagrams there is no room for within `limits`.
    pub(super) fn keep_within(&mut self, limits: Limits) {
        let made = self.made.as_ref();
        let bytes = made.map_or_else(|| self.of.drawn_bytes(), |made| made.drawn_bytes);
        if bytes > limits.all {
            self.change().drop_drawings_over(limits);
        }
    }

    /// The reader has moved: a diagram that was dropped may be drawn again. The
    /// drawings there are stay the same.
    pub(super) fn let_dropped_return(&mut self) {
        if self.of.let_dropped_return()
            && let Some(made) = &mut self.made
        {
            made.plan = None;
        }
    }

    /// Finds out which of the diagrams that are not drawn there is room for within
    /// `limits`, once the drawings are made.
    pub(super) fn plan_within(&mut self, limits: Limits) {
        if let Some(made) = &mut self.made
            && made.missing.has_diagram
            && made.plan.is_none()
        {
            made.plan = Some(self.of.plan(limits));
        }
    }

    pub(super) fn into_diagrams(self) -> Diagrams {
        self.of
    }

    /// The bytes of all pictures.
    pub(super) fn bytes(&self) -> usize {
        let made = self.made.as_ref();
        made.map_or_else(|| self.of.formulas.bytes(), |made| made.bytes)
    }

    /// The drawings for the rooms measured, with the pictures that a test has
    /// `given` unless they are to be `text_only`. When they have to be made,
    /// `count` is one more.
    pub(super) fn drawings(
        &mut self,
        text_only: bool,
        given: &Given,
        count: &mut usize,
    ) -> layout::Drawings {
        let made = self.made.take().filter(|made| made.text_only == text_only);
        let made = made.unwrap_or_else(|| {
            *count += 1;
            let (mut drawings, missing) = self.of.look();
            if !text_only {
                given.add(&self.of.formulas, &mut drawings);
            }
            Made {
                text_only,
                drawings,
                missing,
                plan: None,
                bytes: self.of.formulas.bytes(),
                drawn_bytes: self.of.drawn_bytes(),
            }
        });
        self.made.insert(made).drawings.clone()
    }
}

impl Deref for Kept {
    type Target = Diagrams;

    fn deref(&self) -> &Diagrams {
        &self.of
    }
}
