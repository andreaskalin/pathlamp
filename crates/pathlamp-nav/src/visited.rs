//! The distinct files visited in a project, newest first.

use crate::CAPACITY;

/// One visited file: its path and when it was last visited (Unix
/// seconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub path: String,
    pub at: u64,
}

/// The files visited in a project, deduplicated by path, newest first,
/// at most [`CAPACITY`] long.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Visited {
    entries: Vec<Visit>,
}

impl Visited {
    pub fn new() -> Self {
        Self::default()
    }

    /// A list from entries as kept, newest first: a path seen again
    /// keeps its first (newest) entry and the list is cut at the
    /// capacity.
    pub fn from_entries(entries: impl IntoIterator<Item = Visit>) -> Self {
        let mut kept: Vec<Visit> = Vec::new();
        for entry in entries {
            if kept.len() == CAPACITY {
                break;
            }
            if !kept.iter().any(|k| k.path == entry.path) {
                kept.push(entry);
            }
        }
        Visited { entries: kept }
    }

    /// Records a visit to `path` at `at`: an entry already there moves
    /// to the front with the new time; past the capacity the oldest is
    /// dropped.
    pub fn push(&mut self, path: &str, at: u64) {
        self.entries.retain(|entry| entry.path != path);
        self.entries.insert(
            0,
            Visit {
                path: path.to_owned(),
                at,
            },
        );
        self.entries.truncate(CAPACITY);
    }

    /// The entries, the most recently visited first.
    pub fn entries(&self) -> &[Visit] {
        &self.entries
    }
}
