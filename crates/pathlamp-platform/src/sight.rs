//! The file system as code that follows paths written in a file sees it:
//! by which system's rules a path is read, and what looks at the disk.
//! The two go together so that a test on any system can read paths as
//! Windows does and see every look.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::links::{self, Leads, Node, leads_on};
use crate::os::{Os, current_os};
use crate::paths;

/// What looks at the disk.
pub trait Look: Send + Sync {
    /// Whether `path` is there, symbolic links followed.
    fn exists(&self, path: &Path) -> bool;

    /// The canonical path of `path`, in the form
    /// [`paths::canonicalize`] gives.
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    /// What is at `path`, a link at its end not followed.
    fn node(&self, path: &Path) -> io::Result<Node> {
        links::node(path)
    }
}

/// The disk itself.
struct Disk;

impl Look for Disk {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        paths::canonicalize(path)
    }
}

/// A system's rules for paths, and a [`Look`].
#[derive(Clone)]
pub struct Sight {
    os: Os,
    look: Arc<dyn Look>,
}

impl Default for Sight {
    /// The disk, by the rules of the system this build runs on.
    fn default() -> Sight {
        Sight::new(current_os(), Arc::new(Disk))
    }
}

impl Sight {
    pub fn new(os: Os, look: Arc<dyn Look>) -> Sight {
        Sight { os, look }
    }

    pub fn os(&self) -> Os {
        self.os
    }

    pub fn exists(&self, path: &Path) -> bool {
        self.look.exists(path)
    }

    /// The canonical path of `path`, as [`Look::canonicalize`] gives it.
    pub fn canonical(&self, path: &Path) -> io::Result<PathBuf> {
        self.look.canonicalize(path)
    }

    /// Where `path` leads, for a reader whose own directory is the canonical
    /// `base` ([`leads_on`]).
    pub fn leads(&self, path: &Path, base: &Path) -> Leads {
        leads_on(self.os, path, base, &mut |path| self.look.node(path))
    }

    /// Where `path` leads, looked at from the top of its drive or share: for
    /// a path of the reader's own that was looked at before, on the way to
    /// which something may have been replaced since. A part that the system
    /// does not let be looked at is gone past, as the reader did before: on
    /// a share the rights may begin farther down.
    pub fn leads_by_now(&self, path: &Path) -> Leads {
        if self.os != Os::Windows {
            return Leads::Here;
        }
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let top = path.ancestors().last().unwrap_or(&path);
        leads_on(
            self.os,
            &path,
            top,
            &mut |path| match self.look.node(path) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                    Ok(Node::Directory)
                }
                node => node,
            },
        )
    }

    /// Where the entry `path` of a directory leads that is listed, which is
    /// the reader's own as it is written, and may have links in it.
    pub fn entry_leads(&self, path: &Path) -> Leads {
        if self.os != Os::Windows {
            return Leads::Here;
        }
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Leads::Here;
        };
        // The directory is being looked into, so this contacts nobody new.
        let dir = paths::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        self.leads(&paths::literal(&dir).join(name), &dir)
    }

    /// The canonical path of `path`, when it is there and under the
    /// canonical directory `root`, with every symbolic link followed. A
    /// path that leads away from `root` ([`leads_on`]) is not looked at: on
    /// Windows a look alone contacts another server.
    pub fn canonical_under(&self, root: &Path, path: &Path) -> Option<PathBuf> {
        if self.leads(path, root).away().is_some() {
            return None;
        }
        let path = self.canonical(path).ok()?;
        paths::below_on(self.os, &path, root)?;
        Some(path)
    }
}
