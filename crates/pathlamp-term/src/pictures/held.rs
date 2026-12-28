//! The pictures the terminal has, or may have some of.
//!
//! They are in the order they were begun, which is the order of their
//! deletions. Which of them are whole is asked for each picture on the screen,
//! so that is a set, and it is changed here alone, with the list.

use std::collections::{BTreeSet, HashSet};

use super::Size;
use crate::CellSize;

/// A picture the terminal has, or may have some or all of.
#[derive(Debug)]
struct One {
    id: u32,
    size: Size,
    /// The size of a cell when it was last shown.
    cell: CellSize,
    /// The number of the last frame that showed it.
    frame: u64,
}

#[derive(Debug, Default)]
pub(super) struct Held {
    all: Vec<One>,
    /// Those of which all is there, for certain: they can be placed.
    whole: BTreeSet<u32>,
}

impl Held {
    pub(super) const fn new() -> Held {
        Held {
            all: Vec::new(),
            whole: BTreeSet::new(),
        }
    }

    /// The terminal is sent the picture `id` from its beginning, for a frame
    /// with this number and size of a cell. It has nothing else of it.
    pub(super) fn begin(&mut self, id: u32, size: Size, cell: CellSize, frame: u64) {
        self.remove(id);
        self.all.push(One {
            id,
            size,
            cell,
            frame,
        });
    }

    /// The last of the picture `id`, which was begun, is sent.
    pub(super) fn end(&mut self, id: u32) {
        debug_assert!(self.ids().any(|begun| begun == id));
        self.whole.insert(id);
    }

    pub(super) fn remove(&mut self, id: u32) {
        self.all.retain(|one| one.id != id);
        self.whole.remove(&id);
    }

    /// None is there for certain any more.
    pub(super) fn doubt_all(&mut self) {
        self.whole.clear();
    }

    /// Whether the terminal has all of the picture `id`.
    pub(super) fn is_whole(&self, id: u32) -> bool {
        self.whole.contains(&id)
    }

    /// The frame with this number shows `shown`, in cells of the size `cell`.
    pub(super) fn show(&mut self, shown: &HashSet<u32>, cell: CellSize, frame: u64) {
        for one in &mut self.all {
            if shown.contains(&one.id) {
                (one.cell, one.frame) = (cell, frame);
            }
        }
    }

    /// Removes those last shown in cells of another size than `cell`, and
    /// returns them.
    pub(super) fn remove_other_cells(&mut self, cell: CellSize) -> Vec<u32> {
        let others = self.all.extract_if(.., |one| one.cell != cell);
        let others: Vec<u32> = others.map(|one| one.id).collect();
        for id in &others {
            self.whole.remove(id);
        }
        others
    }

    /// The one that was shown the longest ago, of those not in `shown`.
    pub(super) fn oldest_but(&self, shown: &HashSet<u32>) -> Option<u32> {
        let hidden = self.all.iter().filter(|one| !shown.contains(&one.id));
        hidden.min_by_key(|one| one.frame).map(|one| one.id)
    }

    /// What all take, but for the picture `id`.
    pub(super) fn size_without(&self, id: Option<u32>) -> Size {
        let others = self.all.iter().filter(|one| Some(one.id) != id);
        others.map(|one| one.size).fold(Size::default(), Size::plus)
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = u32> {
        self.all.iter().map(|one| one.id)
    }
}
