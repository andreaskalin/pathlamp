//! A ctags `tags` file, read as a symbol source.

use std::io;
use std::path::Path;

use crate::{Hint, Stamp};

/// An extended-format `tags` file.
pub struct TagsFile {
    stamp: Stamp,
}

impl TagsFile {
    /// The largest unsorted file that is read, in bytes.
    pub const UNSORTED_LIMIT: u64 = 8 << 20;

    /// Reads the header of the file at `path`.
    pub fn open(path: &Path) -> io::Result<TagsFile> {
        let _ = path;
        Ok(TagsFile {
            stamp: Stamp { mtime: 0, size: 0 },
        })
    }

    /// What the file looked like when it was opened.
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }

    /// Whether the file is read by binary search.
    pub fn sorted(&self) -> bool {
        false
    }

    /// Whether a query can be answered: false for a file that has to
    /// be read whole and is too large for that.
    pub fn searchable(&self) -> bool {
        false
    }

    /// The `!_TAG_PROGRAM_NAME` of the header, if any.
    pub fn program(&self) -> Option<&str> {
        None
    }

    /// The entries named exactly `name`.
    pub fn lookup(&self, name: &str) -> Vec<Hint> {
        let _ = name;
        Vec::new()
    }

    /// The entries whose name starts with `text`, `limit` at most.
    pub fn prefix(&self, text: &str, limit: usize) -> Vec<Hint> {
        let _ = (text, limit);
        Vec::new()
    }
}
