//! Looking at and opening a file below a directory, one step at a time,
//! for a path that a file from somebody else wrote. The one that judges
//! the path follows the links itself ([`Tree::node`]) and then opens what
//! it judged ([`Tree::open`]).

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// What one name in a directory is, a symbolic link not followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Directory,
    /// A regular file.
    File,
    /// A symbolic link, and what is written in it.
    Link(PathBuf),
    /// A pipe, a socket, a device.
    Other,
}

/// The files as the judge of a path sees them.
pub trait Tree {
    /// The path of `path` with every link followed, as
    /// [`crate::paths::canonicalize`] gives it.
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    fn node(&self, path: &Path) -> io::Result<Node>;

    /// Opens the regular file `below` the canonical directory `root`,
    /// for reading.
    fn open(&self, root: &Path, below: &Path) -> io::Result<File>;
}

/// The disk itself.
pub struct Disk;

impl Tree for Disk {
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        crate::paths::canonicalize(path)
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        let metadata = std::fs::symlink_metadata(path)?;
        Ok(if metadata.is_symlink() {
            Node::Link(std::fs::read_link(path)?)
        } else if metadata.is_dir() {
            Node::Directory
        } else if metadata.is_file() {
            Node::File
        } else {
            Node::Other
        })
    }

    fn open(&self, root: &Path, below: &Path) -> io::Result<File> {
        Ok(crate::regular::open(&root.join(below))?)
    }
}
