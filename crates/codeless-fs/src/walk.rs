//! Walking a tree: [`walk`] lists the text files under a directory, the
//! ones a project-wide pass (the symbol index, a project search) reads.

use std::path::{Path, PathBuf};

use crate::classify::{Class, classify};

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
/// text, in path order. Symbolic links are not followed and `.git` is
/// never entered. What cannot be read (a directory, a file whose
/// content would decide) is left out: a walk never fails.
pub fn walk(root: &Path, options: WalkOptions) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walk_while(root, options, || true).collect();
    files.sort();
    files
}

/// The files [`walk`] lists, one at a time as the tree is read, for a
/// caller that may stop: `keep_going` is asked at every entry of the
/// tree, file or not, and the walk ends when it says no. Each
/// directory's entries come in name order, a directory's files before
/// those of the next entry beside it.
pub fn walk_while(
    root: &Path,
    options: WalkOptions,
    mut keep_going: impl FnMut() -> bool,
) -> impl Iterator<Item = PathBuf> {
    ignore::WalkBuilder::new(root)
        .standard_filters(options.ignore)
        .hidden(!options.hidden)
        .git_global(false)
        .require_git(false)
        .sort_by_file_name(Ord::cmp)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build()
        .take_while(move |_| keep_going())
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
        .map(ignore::DirEntry::into_path)
        .filter(|path| classify(path).is_ok_and(Class::is_text))
}
