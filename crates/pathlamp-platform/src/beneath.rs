//! Looking at and opening a file below a directory, one step at a time,
//! for a path that a file from somebody else wrote. The one that judges
//! the path follows the links itself ([`Tree::node`]) and then opens what
//! it judged ([`Tree::open`]).

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use crate::links::{self, Node};

/// The files as the judge of a path sees them.
pub trait Tree {
    /// The path of `path` with every link followed, as
    /// [`crate::paths::canonicalize`] gives it.
    fn real_path(&self, path: &Path) -> io::Result<PathBuf>;

    fn node(&self, path: &Path) -> io::Result<Node>;

    /// Opens the regular file `below` the canonical directory `root`,
    /// for reading.
    fn open(&self, root: &Path, below: &Path) -> io::Result<File>;
}

/// The disk itself.
pub struct Disk;

impl Tree for Disk {
    fn real_path(&self, path: &Path) -> io::Result<PathBuf> {
        crate::paths::canonicalize(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        links::node(path)
    }

    fn open(&self, root: &Path, below: &Path) -> io::Result<File> {
        Ok(crate::regular::open_below(root, below)?)
    }
}
