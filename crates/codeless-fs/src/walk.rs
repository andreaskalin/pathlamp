//! Walking a tree: [`walk`] lists the text files under a directory, the
//! ones a project-wide pass (the symbol index, a project search) reads.

use std::path::{Path, PathBuf};

/// Which files a walk leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkOptions {
    /// Leave out what `.gitignore` (and `.ignore`) rules match.
    pub ignore: bool,
    /// Include dotfiles and what lies under dot-directories.
    pub hidden: bool,
}

impl Default for WalkOptions {
    /// The ignore rules honoured, hidden files left out.
    fn default() -> Self {
        WalkOptions {
            ignore: true,
            hidden: false,
        }
    }
}

/// The files under `root` that [`classify`](crate::classify) calls
/// text, in path order.
pub fn walk(_root: &Path, _options: WalkOptions) -> Vec<PathBuf> {
    todo!("walk")
}
