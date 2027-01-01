//! Walking a tree: [`walk`] lists the text files under a directory, the
//! ones a project-wide pass (the symbol index, a project search) reads.

use std::ffi::OsString;
use std::fs::{self, DirEntry, FileType};
use std::io;
use std::path::{Path, PathBuf};

use pathlamp_platform::hidden::is_hidden;
use pathlamp_platform::paths;
use pathlamp_platform::regular::Patience;

use crate::classify::{Class, classify_regular};
use crate::rules::Filter;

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
/// content would decide) is left out: a walk never fails. Under a
/// canonical `root` the paths have the canonical form
/// ([`paths::canonicalize`]).
pub fn walk(root: &Path, options: WalkOptions) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walk_while(root, options, || true).collect();
    files.sort();
    files
}

/// A selection of file types by name (`rust`, `markdown`, ...), from
/// the type definitions of the `ignore` crate, which stay inside this
/// crate.
#[derive(Debug, Clone)]
pub struct FileTypes(ignore::types::Types);

impl FileTypes {
    /// The files of the types `names`. Names the definitions do not
    /// know are the error, in the order given.
    pub fn new(names: &[String]) -> Result<FileTypes, Vec<String>> {
        let known = |names: &[String]| {
            let mut builder = ignore::types::TypesBuilder::new();
            builder.add_defaults();
            for name in names {
                builder.select(name);
            }
            builder.build()
        };
        let unknown: Vec<String> = names
            .iter()
            .filter(|name| known(std::slice::from_ref(name)).is_err())
            .cloned()
            .collect();
        if !unknown.is_empty() {
            return Err(unknown);
        }
        let types = known(names).map_err(|_| names.to_vec())?;
        Ok(FileTypes(types))
    }
}

/// The files [`walk`] lists, one at a time as the tree is read, for a
/// caller that may stop: `keep_going` is asked at every entry of the
/// tree, file or not, left out or not, and the walk ends when it says no. Each
/// directory's entries come in name order, a directory's files before
/// those of the next entry beside it.
pub fn walk_while(
    root: &Path,
    options: WalkOptions,
    keep_going: impl FnMut() -> bool,
) -> impl Iterator<Item = PathBuf> {
    walk_typed_while(root, options, None, keep_going)
}

/// Like [`walk_while`], listing only the files of `types` when given.
pub fn walk_typed_while(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    keep_going: impl FnMut() -> bool,
) -> impl Iterator<Item = PathBuf> {
    walk_within(root, options, types, Patience::default(), keep_going)
}

/// Like [`walk_typed_while`], for a caller that opens the files itself:
/// the walk's own opens and the caller's share `patience`.
pub fn walk_within(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    patience: Patience,
    keep_going: impl FnMut() -> bool,
) -> impl Iterator<Item = PathBuf> {
    entries(root, options, types, &patience, keep_going)
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type.is_file())
        .map(|entry| entry.path)
        .filter(move |path| is_listed_file(path, &patience))
        .map(paths::plain)
}

/// What [`walk`] reads under `root`, files and directories, in its order,
/// but never `.git`. The paths are to be read as they are, and given
/// through [`paths::plain`]. Files are opened within `patience`.
pub(crate) fn entries<K: FnMut() -> bool>(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    patience: &Patience,
    keep_going: K,
) -> Entries<K> {
    let root = paths::literal(root);
    let types = types.map(|FileTypes(types)| types.clone());
    let filter = Filter::new(&root, options.ignore, !options.hidden, types, patience);
    Entries::new(root, filter, keep_going)
}

/// What a directory has, without the directory's handle, which each
/// `DirEntry` keeps open.
struct Child {
    name: OsString,
    path: PathBuf,
    file_type: FileType,
    hidden: bool,
}

/// What a walk comes to and does not leave out.
pub(crate) struct Found {
    pub(crate) path: PathBuf,
    /// Its own: that of a link is a link.
    pub(crate) file_type: FileType,
    /// How many levels it is below the root, which is at 0.
    pub(crate) depth: usize,
}

/// The entries of a tree, one at a time as it is read, each directory's in
/// name order; or a directory that cannot be read, with the reason. The
/// `ignore` crate has such a walk, but opens every ignore file by itself,
/// whatever is behind its name, and what it leaves out by a filter of ours
/// nobody hears of: a walk could not be stopped there.
pub(crate) struct Entries<K> {
    filter: Filter,
    /// Asked at each entry, before it is matched with the filter.
    keep_going: K,
    /// The most levels below the root that are read.
    deepest: usize,
    /// Whether a `.git` is an entry.
    git: bool,
    /// The root, before it has been given.
    root: Option<PathBuf>,
    /// The directory given last, which is read when the next entry is
    /// asked for.
    next: Option<PathBuf>,
    /// What is left of each directory from the root down to the one that
    /// the walk is in.
    left: Vec<std::vec::IntoIter<Child>>,
}

impl<K: FnMut() -> bool> Entries<K> {
    pub(crate) fn new(root: PathBuf, filter: Filter, keep_going: K) -> Entries<K> {
        Entries {
            filter,
            keep_going,
            deepest: usize::MAX,
            git: false,
            root: Some(root),
            next: None,
            left: Vec::new(),
        }
    }

    /// Only what is in the root, and not below that.
    pub(crate) fn of_the_root(mut self) -> Entries<K> {
        self.deepest = 1;
        self
    }

    /// With each `.git`.
    pub(crate) fn with_git(mut self) -> Entries<K> {
        self.git = true;
        self
    }

    /// The root as an entry, when it is there. Through a link it is walked
    /// too.
    fn start(&mut self, root: PathBuf) -> Option<Found> {
        let file_type = fs::symlink_metadata(&root).ok()?.file_type();
        if root.is_dir() {
            self.next = Some(root.clone());
        }
        Some(Found {
            path: root,
            file_type,
            depth: 0,
        })
    }

    /// The next entry of the directories that are read.
    fn next_left(&mut self) -> Option<Child> {
        loop {
            match self.left.last_mut()?.next() {
                Some(entry) => return Some(entry),
                None => self.left.pop(),
            };
        }
    }
}

impl<K: FnMut() -> bool> Iterator for Entries<K> {
    type Item = Result<Found, (PathBuf, io::Error)>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(root) = self.root.take() {
            return match (self.keep_going)() {
                true => self.start(root).map(Ok),
                false => None,
            };
        }
        if let Some(dir) = self.next.take() {
            match in_name_order(&dir) {
                Ok(entries) => self.left.push(entries),
                Err(error) => return Some(Err((dir, error))),
            }
        }
        while let Some(child) = self.next_left() {
            if !(self.keep_going)() {
                self.left.clear();
                return None;
            }
            if !self.git && child.name == ".git" {
                continue;
            }
            let depth = self.left.len();
            let Child {
                path, file_type, ..
            } = child;
            let is_dir = file_type.is_dir();
            if !self.filter.keeps(&path, depth, is_dir, child.hidden) {
                continue;
            }
            if is_dir && depth < self.deepest {
                self.next = Some(path.clone());
            }
            return Some(Ok(Found {
                path,
                file_type,
                depth,
            }));
        }
        None
    }
}

/// What is in `dir`; an entry that cannot be read is left out.
fn in_name_order(dir: &Path) -> io::Result<std::vec::IntoIter<Child>> {
    let child = |entry: DirEntry| {
        let path = entry.path();
        Some(Child {
            name: entry.file_name(),
            file_type: entry.file_type().ok()?,
            hidden: is_hidden(&path, || entry.metadata().ok()),
            path,
        })
    };
    let entries = fs::read_dir(dir)?.filter_map(Result::ok);
    let mut children: Vec<Child> = entries.filter_map(child).collect();
    children.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(children.into_iter())
}

/// Whether [`walk`] lists the regular file at `path`, which the walk's
/// filters let through: it does when the file is text. A file that has
/// to be opened to tell is opened within `patience`.
pub(crate) fn is_listed_file(path: &Path, patience: &Patience) -> bool {
    classify_regular(path, patience).is_ok_and(Class::is_text)
}
