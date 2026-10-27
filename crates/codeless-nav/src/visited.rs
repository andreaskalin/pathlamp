//! The distinct files visited in a project, newest first.

/// One visited file: its path and when it was last visited (Unix
/// seconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub path: String,
    pub at: u64,
}

/// The files visited in a project, deduplicated by path, newest first,
/// at most [`CAPACITY`](crate::CAPACITY) long.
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
        let _ = entries.into_iter().count();
        todo!("visited: from_entries")
    }

    /// Records a visit to `path` at `at`: an entry already there moves
    /// to the front with the new time; past the capacity the oldest is
    /// dropped.
    pub fn push(&mut self, path: &str, at: u64) {
        let _ = (path, at);
        todo!("visited: push")
    }

    /// The entries, the most recently visited first.
    pub fn entries(&self) -> &[Visit] {
        &self.entries
    }
}
