//! The index on disk: one JSON file per root under `<cache>/index/`,
//! named by a hash of the root's path. It holds the id of the source
//! that found the symbols and, per file, its stamp and symbols. A file
//! that is missing, unreadable, damaged, written for another root or
//! by another source is no cache at all: nothing here fails for what
//! the cache holds, and deleting it only costs the next index.

use std::io;
use std::path::{Path, PathBuf};

use crate::Index;

/// Where the cache of the tree at `root` lies under the cache
/// directory `cache`: `root` is the tree's canonical path.
pub fn file(_cache: &Path, _root: &Path) -> PathBuf {
    todo!("cache::file")
}

/// The cached index of the tree at `root` as the source `source`
/// found it; `None` when there is no such cache.
pub fn load(_cache: &Path, _root: &Path, _source: &str) -> Option<Index> {
    todo!("cache::load")
}

/// Writes `index`, found by the source `source`, as the cache of the
/// tree at `root`, in place of any other: the file is whole or absent
/// at every moment, since it is written beside itself and renamed.
pub fn save(_cache: &Path, _root: &Path, _source: &str, _index: &Index) -> io::Result<()> {
    todo!("cache::save")
}
