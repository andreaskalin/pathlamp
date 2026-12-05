//! Watching a tree for changes, debounced, under the ignore rules.

use std::io;
use std::path::{Path, PathBuf};

/// What happened to a file, as the watcher saw it at the end of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Created,
    Modified,
    Removed,
}

/// A file that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub kind: ChangeKind,
}

/// Reports changes to the files under a directory.
pub struct TreeWatcher;

impl TreeWatcher {
    /// Watches `root` and returns; the rest of the tree is walked on the
    /// watcher's thread. `on_change` is called from that thread, once per
    /// `DEBOUNCE` window, files only.
    pub fn new(
        _root: &Path,
        _on_change: impl Fn(Vec<Change>) + Send + 'static,
    ) -> io::Result<TreeWatcher> {
        todo!()
    }

    pub fn watched_directories(&self) -> usize {
        todo!()
    }

    /// True until the first walk has ended.
    pub fn is_scanning(&self) -> bool {
        todo!()
    }

    /// Why part of the tree is not watched, if so.
    pub fn unwatched(&self) -> Option<String> {
        todo!()
    }
}
