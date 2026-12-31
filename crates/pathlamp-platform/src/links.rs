//! Where a path leads when a program looks at it, found out without such
//! a look: on Windows a symbolic link or a junction may lead to a server,
//! which a look at anything behind it contacts.

use std::io;
use std::path::{Path, PathBuf};

use crate::os::Os;

/// What is at a path, a symbolic link not followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Directory,
    /// A regular file.
    File,
    /// A symbolic link or a junction, and what is written in it.
    Link(PathBuf),
    /// A pipe, a socket, a device.
    Other,
}

/// What is at `path` on the disk, a link at its end not followed.
pub fn node(path: &Path) -> io::Result<Node> {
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

/// Where a path leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leads {
    /// Nowhere: a part of it is not there.
    Nowhere,
    /// To this computer, or to the server that the base is on.
    Here,
    /// Not there, or nobody can tell: it is not to be looked at unless the
    /// reader asks for it.
    Away(Why),
}

/// Why a path is said to lead away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    /// It leads to another server, or to a device.
    Elsewhere,
    /// Where it leads cannot be told: a link that cannot be read, or whose
    /// text says it in no way that is sure, or too many links.
    Untold,
}

/// Where `path` leads on `os`, for a reader whose own directory is the
/// canonical `base`. `node` says what one path is, a link at its end not
/// followed, and is all that looks at the disk. It is never asked for a
/// path with a link before its end, and never off Windows.
pub fn leads_on(
    _os: Os,
    _path: &Path,
    _base: &Path,
    _node: &mut dyn FnMut(&Path) -> io::Result<Node>,
) -> Leads {
    // Not written yet: as if no link led away.
    Leads::Here
}
