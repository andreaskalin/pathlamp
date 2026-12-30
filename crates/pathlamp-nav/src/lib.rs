//! Navigation: what the session remembers about where the reader has
//! been. Pure logic over [`Location`]s; the commands that read files and
//! hold the current location are in `pathlamp-core`.
//!
//! # History
//!
//! [`HistoryStack`] has browser semantics (vim's `jumpoptions=stack`):
//! going back and then jumping somewhere new discards every entry ahead.
//! Its entries include the current one, at [`index`](HistoryStack::index).
//! Each move first rewrites that entry with the location being left, as
//! the client last reported it, so going back restores what was on
//! screen and not just the cursor. A location left in another file than
//! the entry's (the current document was closed, and the session fell
//! back to another) never overwrites it: a jump records that place as an
//! entry of its own, and going through the history leaves it out.
//!
//! # Marks
//!
//! [`Marks`] are named locations with vi scoping: lower-case local to a
//! document, upper-case global, `'` the position before the last jump.

mod anchor;
mod breadcrumbs;
mod changed_line;
mod complete;
mod directory;
mod implicit;
mod lines;
mod marks;
mod matching;
mod runs;
mod visited;

use pathlamp_model::Location;

pub use anchor::{Heading, ReAnchor, Stage, anchor_of, re_anchor, re_anchor_location};
pub use breadcrumbs::{Segment, segments};
pub use changed_line::first_differing_line;
pub use complete::complete_path;
pub use directory::{
    CursorMemory, TreeNode, cursor_after_relist, directory_document, entry_line, filter_tree,
    filter_tree_with, find_node_mut, line_start, parent_directory, rows, sort_entries,
    tree_document,
};
pub use implicit::{
    Candidate, Found, Identifier, candidates, encode_path, identifiers, split_position,
    suffix_matches, weave,
};
pub use lines::Lines as ComparedLines;
pub use marks::{InvalidName, Marks, PREVIOUS};
pub use matching::{Direction, filter_indices, find, matches};
pub use pathlamp_fs::percent_decode;
pub use visited::{Visit, Visited};

/// The URL schemes a link target may have to count as an external URL
/// rather than a path.
pub const URL_SCHEMES: &[&str] = &["https", "http", "mailto", "ftp", "ftps"];

/// Whether a link target is an external URL: one of [`URL_SCHEMES`]
/// (case-insensitive) followed by `:`. `C:\x` and `file.md:12` are not.
pub fn is_external_url(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        URL_SCHEMES
            .iter()
            .any(|known| known.eq_ignore_ascii_case(scheme))
    })
}

#[cfg(test)]
mod url_tests {
    use super::is_external_url;

    #[test]
    fn known_schemes_are_urls() {
        for t in ["https://a.b/c", "HTTP://x", "mailto:a@b.c", "ftp://h/f"] {
            assert!(is_external_url(t), "{t}");
        }
    }

    #[test]
    fn paths_are_not_urls() {
        for t in [
            "C:\\x",
            "file.md:12",
            "docs/a.md:12:3",
            "other.md#a",
            "https",
            "httpsx:y",
            "",
        ] {
            assert!(!is_external_url(t), "{t}");
        }
    }
}

/// How many entries a [`HistoryStack`] keeps; the oldest is evicted
/// first. A constant until options exist.
pub const CAPACITY: usize = 1000;

/// The session's navigation history: an ordered list of locations, the
/// oldest first, and the index of the current one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryStack {
    entries: Vec<Location>,
    /// Meaningless while `entries` is empty, else always in range.
    index: usize,
    /// The index of the entry held, see [`hold`](HistoryStack::hold).
    held: Option<usize>,
}

impl HistoryStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every entry, the oldest first.
    pub fn entries(&self) -> &[Location] {
        &self.entries
    }

    /// Replaces every entry of the document at `path` by what `f` makes
    /// of it, as a reload re-anchors them; other entries and the index
    /// stay.
    pub fn map_path(&mut self, path: &str, mut f: impl FnMut(&Location) -> Location) {
        for entry in self.entries.iter_mut().filter(|e| e.path == path) {
            *entry = f(entry);
        }
    }

    /// Removes every entry of the document at `path`, which cannot be
    /// opened again. The current entry stays the current one; when it is
    /// removed, the entry before it becomes current, or the first left.
    /// Neighbours that are then at the same place are joined, the newer
    /// kept.
    pub fn remove_path(&mut self, path: &str) {
        let mut index = 0;
        // Held in an empty stack, it is still to come.
        let mut held = self.held.filter(|_| self.is_empty());
        let mut kept: Vec<Location> = Vec::with_capacity(self.entries.len());
        for (i, entry) in self.entries.drain(..).enumerate() {
            if entry.path == path {
                continue;
            }
            match kept.last_mut() {
                Some(last) if last.same_place(&entry) => *last = entry,
                _ => kept.push(entry),
            }
            if i <= self.index {
                index = kept.len() - 1;
            }
            if self.held == Some(i) {
                held = Some(kept.len() - 1);
            }
        }
        self.entries = kept;
        self.index = index;
        self.held = held;
    }

    /// The index of the current entry; `None` when the stack is empty.
    pub fn index(&self) -> Option<usize> {
        (!self.is_empty()).then_some(self.index)
    }

    /// The current entry, as last written: a move rewrites it with the
    /// location being left.
    pub fn current(&self) -> Option<&Location> {
        self.entries.get(self.index)
    }

    /// Holds on to the current entry, instead of the one held before:
    /// [`held`](HistoryStack::held) says where it is from now on. In an
    /// empty stack that is the entry it gets first: the location left by
    /// the next jump.
    pub fn hold(&mut self) {
        self.held = Some(self.index().unwrap_or(0));
    }

    /// The index the entry held has now, or will have when the stack was
    /// empty and still is. `None` when it has left the stack, or when none
    /// was held.
    pub fn held(&self) -> Option<usize> {
        self.held
    }

    /// Makes `location` the one entry of an empty stack; does nothing to
    /// a stack that has entries.
    pub fn seed(&mut self, location: Location) {
        if self.is_empty() {
            self.entries.push(location);
            self.index = 0;
        }
    }

    /// The entry point of every jump. Rewrites the current entry with
    /// `leaving`, the location being left (or, on an empty stack, makes
    /// it the first entry), discards every entry after the current one,
    /// appends `destination` and makes it current. When `leaving` is in
    /// another file than the current entry, that entry is kept and
    /// `leaving` is appended before `destination`. Consecutive entries
    /// at the same place ([`Location::same_place`]) are stored once, the
    /// newer kept; past [`CAPACITY`] the oldest entries are evicted.
    pub fn push(&mut self, leaving: Option<Location>, destination: Location) {
        if let Some(leaving) = leaving {
            if self.is_empty() {
                self.seed(leaving);
            } else if self.rewrite_current(&leaving) {
                self.merge_with_previous();
            } else {
                self.append(leaving);
            }
        }
        self.append(destination);
    }

    /// Discards every entry after the current one, adds `location` after
    /// it (replacing it when it is at the same place) and makes that the
    /// current entry, evicting the oldest past [`CAPACITY`].
    fn append(&mut self, location: Location) {
        self.entries.truncate(self.index + 1);
        self.held = self.held.filter(|&held| held <= self.index);
        match self.entries.last_mut() {
            Some(last) if last.same_place(&location) => *last = location,
            _ => self.entries.push(location),
        }
        let excess = self.entries.len().saturating_sub(CAPACITY);
        self.entries.drain(..excess);
        self.held = self.held.and_then(|held| held.checked_sub(excess));
        self.index = self.entries.len() - 1;
    }

    /// The entry `delta` steps from the current one (negative: back),
    /// or `None` when there is none.
    pub fn peek(&self, delta: i64) -> Option<&Location> {
        self.entries.get(self.target(delta)?)
    }

    /// Moves `delta` entries (negative: back) and returns the entry
    /// moved to. Before moving, the current entry is rewritten with
    /// `leaving`, when there is one in the entry's file. When fewer than
    /// `delta` entries lie in that direction, nothing changes and it
    /// returns `None`.
    pub fn step(&mut self, leaving: Option<Location>, delta: i64) -> Option<&Location> {
        let target = self.target(delta)?;
        if let Some(leaving) = &leaving {
            self.rewrite_current(leaving);
        }
        self.index = target;
        self.entries.get(target)
    }

    /// Moves to the entry at `index`, by absolute position, discarding
    /// nothing, and returns it. Before moving, the current entry is
    /// rewritten with `leaving`, when there is one in the entry's file.
    /// `None`, changing nothing, when `index` is out of range.
    pub fn jump_to(&mut self, leaving: Option<Location>, index: usize) -> Option<&Location> {
        if index >= self.entries.len() {
            return None;
        }
        if let Some(leaving) = &leaving {
            self.rewrite_current(leaving);
        }
        self.index = index;
        self.entries.get(index)
    }

    /// Rewrites the current entry with `leaving`, the location being
    /// left; false, changing nothing, when that is in another file.
    fn rewrite_current(&mut self, leaving: &Location) -> bool {
        let entry = &mut self.entries[self.index];
        let same_file = entry.path == leaving.path;
        if same_file {
            entry.clone_from(leaving);
        }
        same_file
    }

    fn target(&self, delta: i64) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        let target = i64::try_from(self.index).ok()?.checked_add(delta)?;
        usize::try_from(target)
            .ok()
            .filter(|&t| t < self.entries.len())
    }

    /// After the current entry was rewritten: if the entry before it is
    /// at the same place, the rewritten one replaces it.
    fn merge_with_previous(&mut self) {
        if self.index > 0 && self.entries[self.index - 1].same_place(&self.entries[self.index]) {
            self.entries.remove(self.index - 1);
            self.held = self
                .held
                .map(|held| if held >= self.index { held - 1 } else { held });
            self.index -= 1;
        }
    }
}
