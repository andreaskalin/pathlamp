//! The filesystem side of pathlamp: what a link target string means on
//! disk. [`resolve`] is the one function that turns a target into a path,
//! an existence check and an optional anchor or line, so that following a
//! link, checking links and detecting implicit links all agree.
//!
//! This crate does I/O (it asks the filesystem whether paths exist) but
//! reads no environment: the project root's fallback is an argument.

mod classify;
mod editorconfig;
mod ignored;
mod image;
mod image_file;
mod kept;
mod left_out;
mod list;
mod project_key;
mod rules;
mod tree_watch;
mod walk;
mod watch;

pub use classify::{Class, MARKDOWN_EXTENSIONS, classify};
pub use editorconfig::{EditorConfig, editorconfig, editorconfig_in};
pub use ignored::ignored_ancestor;
pub use image::{
    HEADER_BYTES, ImageShape, image_shape_in, image_size, image_size_in, image_size_of, is_image,
};
pub use image_file::{ImageFile, ImageRoot};
pub use kept::{Kept, LOCK_PATIENCE, NotWritten, lock_kept, read_kept, write_kept};
pub use left_out::{LeftOut, Untold, leave_out};
pub use list::{
    Entry, EntryError, Kind, ListOptions, SortKey, link_away, list, list_in, list_while,
    natural_cmp, sort, stat, stat_in,
};
pub use pathlamp_platform::private::Lock;
pub use project_key::project_key;
pub use tree_watch::{Change, ChangeKind, TreeWatcher};
pub use walk::{FileTypes, WalkOptions, walk, walk_typed_while, walk_while, walk_within};
pub use watch::{
    DEBOUNCE, RACY_MARGIN, Read, Stamp, Watcher, coalesce, hash_of, hashes_made_on_this_thread,
    is_racy, stamp_in, stamp_of,
};

use std::path::{Component, Path, PathBuf};

use pathlamp_platform::links::Why;
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;

/// A line and column, both 1-based. The column is 1 when the target gave
/// only a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinePos {
    pub line: usize,
    pub col: usize,
}

/// What a link target resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The target as resolved: joined to a directory, not canonicalised.
    /// When nothing exists it is the candidate next to the document.
    pub path: PathBuf,
    pub exists: bool,
    /// A heading slug (`#usage`); never set together with `pos`.
    pub anchor: Option<String>,
    /// A line (`#L10`, `:12`, `:12:5`).
    pub pos: Option<LinePos>,
    /// The resolved path, with symbolic links followed, is not inside the
    /// project root.
    pub outside_root: bool,
    /// The target is on another server than the document, or a link on the
    /// way to it leads to one, or may, and nobody asked for it, so it was not
    /// looked at: `exists` is then false and `outside_root` true.
    pub unchecked: bool,
}

/// Who asks what a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The text it is written in, which is only shown: another server
    /// than the document's is not contacted.
    Text,
    /// The reader, who follows it or names it in a command.
    Reader,
}

/// Resolves `target`, as written in the document `from`.
///
/// A relative target is tried against `from`'s directory first, then
/// against the project root: the nearest ancestor of `from` that contains
/// `.git`, else `fallback_root`. As in a URL, a `#L<n>`, `#<slug>` or
/// `:<line>[:<col>]` suffix is split off the target as written, and only
/// then are the path and the slug percent-decoded, so that `%23` is a `#`
/// of the name. A target that matches nothing is still returned, with
/// `exists` false.
///
/// A target on another server than `from`'s directory, by its text or by a
/// link on the way to it, is not looked at and comes back `unchecked`: on
/// Windows a look alone contacts that server. The project root's server is
/// the reader's own as well: a name that is not found beside the document is
/// looked for under a root on a share. [`resolve_in`] looks anywhere when the
/// reader asks.
pub fn resolve(target: &str, from: &Path, fallback_root: &Path) -> Resolved {
    resolve_in(&Sight::default(), Ask::Text, target, from, fallback_root)
}

/// [`resolve`] in `sight`, for `ask`: nothing else looks at the disk.
pub fn resolve_in(
    sight: &Sight,
    ask: Ask,
    target: &str,
    from: &Path,
    fallback_root: &Path,
) -> Resolved {
    let from_abs = absolute(from);
    // The directory at the top of a drive or a share has no parent.
    let base = from_abs.parent().unwrap_or(&from_abs);
    resolve_for(sight, ask, target, from, base, fallback_root)
}

/// [`resolve_in`] for a document whose own server is not that of its
/// path, as a generated one has no directory: it is that of `base`.
pub fn resolve_for(
    sight: &Sight,
    ask: Ask,
    target: &str,
    from: &Path,
    base: &Path,
    fallback_root: &Path,
) -> Resolved {
    let (name, anchor, pos) = split_suffix(target);
    let name = percent_decode(name);
    let name = name.as_str();

    let from_dir = from.parent().unwrap_or(Path::new(""));
    let is_elsewhere = |path: &Path, base: &Path| {
        ask == Ask::Text && paths::other_server_on(sight.os(), path, base)
    };
    let leads_away = |path: &Path, base: &Path| {
        is_elsewhere(path, base)
            || ask == Ask::Text && sight.leads(&absolute(path), base).away().is_some()
    };

    let is_relative = !name.is_empty() && !Path::new(name).is_absolute();
    let beside = if name.is_empty() {
        from.to_path_buf()
    } else if is_relative {
        paths::join_on(sight.os(), from_dir, name)
    } else {
        PathBuf::from(name)
    };
    // Before the first look at any part of it.
    let is_away = if name.is_empty() {
        // The document itself, which may be a generated one with no file.
        from.is_absolute() && leads_away(from, base)
    } else {
        is_elsewhere(Path::new(name), base) || leads_away(&beside, base)
    };
    if is_away {
        return unchecked(beside, anchor, pos);
    }

    let root = project_root(sight, &absolute(from)).unwrap_or_else(|| absolute(fallback_root));
    let path = if is_relative && !sight.exists(&beside) {
        let under_root = paths::join_on(sight.os(), &root, name);
        if is_elsewhere(&under_root, &root) {
            beside
        } else if leads_away(&under_root, &root) {
            return unchecked(beside, anchor, pos);
        } else if sight.exists(&under_root) {
            under_root
        } else {
            beside
        }
    } else {
        beside
    };

    let exists = sight.exists(&path);
    let outside_root = paths::below_on(
        sight.os(),
        &canonical_lossy(sight, &path),
        &canonical_lossy(sight, &root),
    )
    .is_none();
    Resolved {
        path,
        exists,
        anchor,
        pos,
        outside_root,
        unchecked: false,
    }
}

/// What is told of a target at `path` that is not looked at.
fn unchecked(path: PathBuf, anchor: Option<String>, pos: Option<LinePos>) -> Resolved {
    Resolved {
        path,
        exists: false,
        anchor,
        pos,
        outside_root: true,
        unchecked: true,
    }
}

/// Splits `#L<digits>`, `#<text>` or `:<digits>[:<digits>]` off the end;
/// the fragment is percent-decoded, the name is as written.
fn split_suffix(target: &str) -> (&str, Option<String>, Option<LinePos>) {
    if let Some((name, fragment)) = target.split_once('#') {
        let fragment = percent_decode(fragment);
        if let Some(digits) = fragment.strip_prefix('L')
            && let Some(line) = number(digits)
        {
            return (name, None, Some(LinePos { line, col: 1 }));
        }
        if !fragment.is_empty() {
            return (name, Some(fragment), None);
        }
        return (name, None, None);
    }
    if let Some((rest, col)) = target.rsplit_once(':')
        && let Some(col) = number(col)
    {
        if let Some((name, line)) = rest.rsplit_once(':')
            && let Some(line) = number(line)
            && is_name(name)
        {
            return (name, None, Some(LinePos { line, col }));
        }
        if is_name(rest) {
            return (rest, None, Some(LinePos { line: col, col: 1 }));
        }
    }
    (target, None, None)
}

/// A decimal number, digits only.
fn number(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Whether `path` starts with a Windows drive, on any system.
fn is_on_a_drive(path: &str) -> bool {
    matches!(path.as_bytes(), [drive, b':', b'\\', ..] if drive.is_ascii_alphabetic())
        || matches!(
            Path::new(path).components().next(),
            Some(Component::Prefix(_))
        )
}

/// A file name that a `:line` may follow: not empty and not just a
/// Windows drive letter (`C:12`).
fn is_name(name: &str) -> bool {
    !name.is_empty() && !(name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic())
}

/// `%XX` sequences replaced by their bytes, as in the path of a target.
/// If the result is not UTF-8 the text is returned as it was.
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(hi * 16 + lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

fn hex(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|d| d as u8)
}

/// The project root of `path`, as [`resolve`] takes it: the nearest
/// ancestor of `path` that contains `.git` (`path` itself, when it is a
/// directory that does), else `fallback_root`.
pub fn project_root_of(path: &Path, fallback_root: &Path) -> PathBuf {
    project_root_in(&Sight::default(), path, fallback_root)
}

/// [`project_root_of`] in `sight`: a `.git` is looked for there. A `path`
/// that leads away is not looked at, and is taken for no directory.
pub fn project_root_in(sight: &Sight, path: &Path, fallback_root: &Path) -> PathBuf {
    let path = absolute(path);
    // An open document may have been replaced by a link since it was read.
    let above = path.parent().unwrap_or(&path);
    let leads_away = sight.leads(&path, above).away().is_some();
    if !leads_away && path.is_dir() && has_git(sight, &path) {
        return path;
    }
    project_root(sight, &path).unwrap_or_else(|| absolute(fallback_root))
}

/// The nearest ancestor directory of `from` that contains `.git` (a
/// directory, or a file as in worktrees and submodules).
fn project_root(sight: &Sight, from: &Path) -> Option<PathBuf> {
    from.ancestors()
        .skip(1)
        .find(|dir| has_git(sight, dir))
        .map(Path::to_path_buf)
}

/// Whether there is a `.git` in `dir`. One that leads away is there, and is
/// not looked at; one that may not be looked at is none.
fn has_git(sight: &Sight, dir: &Path) -> bool {
    let git = dir.join(".git");
    match sight.leads(&git, dir).away() {
        Some(why) => why != Why::Unseen,
        None => sight.exists(&git),
    }
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// An absolute path with symbolic links followed as far as the path
/// exists and `..` applied; the rest, which does not exist, is kept as
/// written.
fn canonical_lossy(sight: &Sight, path: &Path) -> PathBuf {
    let mut current = PathBuf::new();
    for component in absolute(path).components() {
        match component {
            Component::ParentDir => {
                current.pop();
            }
            Component::CurDir => {}
            // `C:` alone is the current directory of that drive.
            Component::Prefix(_) => current.push(component),
            other => {
                current.push(other);
                if let Ok(real) = sight.canonical(&current) {
                    current = real;
                }
            }
        }
    }
    current
}

/// `path` and, if given, a position, as a link target that [`resolve`]
/// reads back as the same: `%` and `#` are percent-encoded. A position
/// is written `:<line>:<col>`; without one, the colon of a name that
/// ends as a position does (`app:8080`) is encoded too. A relative path
/// that would read as a URL or a drive gets `./` before it.
pub fn target_of(path: &str, pos: Option<LinePos>) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        match c {
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            c => out.push(c),
        }
    }
    // A colon before the first separator ends what reads as a scheme,
    // and a position puts one behind a name of letters (`http:3:1`).
    let first = out.split(std::path::is_separator).next();
    let letters = pos.is_some() && out.bytes().all(|b| b.is_ascii_alphabetic());
    if (letters || first.is_some_and(|name| name.contains(':'))) && !is_on_a_drive(path) {
        out.insert_str(0, "./");
    }
    match pos {
        Some(LinePos { line, col }) => format!("{out}:{line}:{col}"),
        None => {
            if split_suffix(&out).2.is_some()
                && let Some(colon) = out.rfind(':')
            {
                out.replace_range(colon..=colon, "%3A");
            }
            out
        }
    }
}
