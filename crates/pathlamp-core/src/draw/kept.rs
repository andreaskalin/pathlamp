//! What is known of a document's diagrams, formulas and images, with the
//! drawings that were made of it by going through them all.
//!
//! **Kept until it changes.** A client asks at every key, and a document can
//! have thousands of formulas. So its drawings are made once, and all who ask
//! are given the same ones. They depend on
//!
//! * the answers of the jobs, and the bitmaps that were dropped, by which the
//!   size of a formula or an image stays known but it is missing;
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

use pathlamp_layout as layout;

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
    /// Those of all pictures there are.
    bytes: usize,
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
        self.of
            .is_under_way(self.made.as_ref().map(|made| &made.missing))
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
                bytes: self.of.formulas.bytes(),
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
