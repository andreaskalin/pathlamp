//! Walking a tree: [`walk`] lists the text files under a directory, the
//! ones a project-wide pass (the symbol index, a project search) reads.

use std::path::{Path, PathBuf};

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
/// tree, file or not, and the walk ends when it says no. Each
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
pub(crate) fn walk_within(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    patience: Patience,
    mut keep_going: impl FnMut() -> bool,
) -> impl Iterator<Item = PathBuf> {
    typed_builder(root, options, types, &patience)
        .build()
        .take_while(move |_| keep_going())
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
        .map(ignore::DirEntry::into_path)
        .filter(move |path| is_listed_file(path, &patience))
        .map(paths::plain)
}

/// A walk of `root` with the filters of `options`, in name order, that
/// never enters `.git`: what [`walk`] reads, files and directories. Its
/// paths are to be read as they are, and given through [`paths::plain`].
/// It is to be built once, and opens files within `patience`.
pub(crate) fn builder(
    root: &Path,
    options: WalkOptions,
    patience: &Patience,
) -> ignore::WalkBuilder {
    typed_builder(root, options, None, patience)
}

/// [`builder`] with only the files of `types` when given.
fn typed_builder(
    root: &Path,
    options: WalkOptions,
    types: Option<&FileTypes>,
    patience: &Patience,
) -> ignore::WalkBuilder {
    let root = paths::literal(root);
    let types = types.map(|FileTypes(types)| types.clone());
    let filter = Filter::new(&root, options.ignore, !options.hidden, types, patience);
    let mut walker = unfiltered(&root);
    walker
        .sort_by_file_name(Ord::cmp)
        .filter_entry(move |entry| entry.file_name() != ".git" && filter.keeps(entry));
    walker
}

/// A walk of `root` that leaves nothing out: the `ignore` crate opens
/// every ignore file by itself, whatever is behind its name, so all of
/// its filters are off and [`Filter`] has their part.
pub(crate) fn unfiltered(root: &Path) -> ignore::WalkBuilder {
    let mut walker = ignore::WalkBuilder::new(root);
    walker.standard_filters(false);
    walker
}

/// Whether [`walk`] lists the regular file at `path`, which the walk's
/// filters let through: it does when the file is text. A file that has
/// to be opened to tell is opened within `patience`.
pub(crate) fn is_listed_file(path: &Path, patience: &Patience) -> bool {
    classify_regular(path, patience).is_ok_and(Class::is_text)
}
