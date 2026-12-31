//! Directory listing: [`list`] reads one directory, [`stat`] describes one
//! path, both as [`Entry`] values. A path whose metadata cannot be read is
//! still an entry, with [`Entry::error`] set: only the listed directory
//! itself can fail a call.

use std::cmp::Ordering;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pathlamp_platform::links::Why;
use pathlamp_platform::paths;
use pathlamp_platform::regular::Patience;
use pathlamp_platform::sight::Sight;

use crate::rules::Filter;
use crate::walk::Entries;

/// What a directory entry is. A symbolic link is a `Symlink` whatever it
/// points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

impl Kind {
    fn rank(self) -> u8 {
        match self {
            Kind::Dir => 0,
            Kind::File => 1,
            Kind::Symlink => 2,
            Kind::Other => 3,
        }
    }
}

/// Why an entry's metadata could not be read: `1001` for a missing target
/// (a broken symbolic link), `1003` for anything else, such as a link that
/// leads to another server and is not followed, as the command error codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryError {
    pub code: i32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    /// Bytes; absent for directories and failed entries.
    pub size: Option<u64>,
    /// Seconds since the Unix epoch; absent for directories and failed
    /// entries.
    pub mtime: Option<i64>,
    pub error: Option<EntryError>,
    /// The entry is a directory, or a link to one: it sorts with the
    /// directories.
    pub is_dir_like: bool,
}

/// The key a listing is sorted by, after directories.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Mtime,
    Kind,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ListOptions {
    /// Include dotfiles.
    pub hidden: bool,
    /// Leave out what `.gitignore` (and `.ignore`) rules match.
    pub ignore: bool,
    pub sort: SortKey,
}

/// Lists `dir`. Fails only when `dir` itself cannot be read. In a
/// canonical `dir` the paths of the entries have the canonical form
/// ([`paths::canonicalize`]).
pub fn list(dir: &Path, options: ListOptions) -> io::Result<Vec<Entry>> {
    list_in(&Sight::default(), dir, options)
}

/// [`list`] in `sight`, which says whether a link in `dir` leads away.
pub fn list_in(sight: &Sight, dir: &Path, options: ListOptions) -> io::Result<Vec<Entry>> {
    list_while(sight, dir, options, || true)
}

/// Lists `dir` as [`list_in`] does, for a caller that may stop:
/// `keep_going` is asked at every entry, left out or not, and what it says
/// no to ends the list, which is not whole then.
pub fn list_while(
    sight: &Sight,
    dir: &Path,
    options: ListOptions,
    mut keep_going: impl FnMut() -> bool,
) -> io::Result<Vec<Entry>> {
    let dir = paths::literal(dir);
    let found: Vec<PathBuf> = if options.ignore {
        ignored_filtered(&dir, &mut keep_going)?
    } else {
        std::fs::read_dir(&dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect()
    };
    let mut entries: Vec<Entry> = found
        .into_iter()
        .filter(|p| options.hidden || !is_hidden(p))
        .take_while(|_| keep_going())
        .map(|p| stat_in(sight, &paths::plain(p)))
        .collect();
    sort(&mut entries, options.sort);
    Ok(entries)
}

fn ignored_filtered(dir: &Path, keep_going: impl FnMut() -> bool) -> io::Result<Vec<PathBuf>> {
    // Fail like the plain listing does when the directory is unreadable.
    std::fs::read_dir(dir)?;
    let filter = Filter::new(dir, true, false, None, &Patience::default());
    let entries = Entries::new(dir.to_path_buf(), filter, keep_going)
        .of_the_root()
        .with_git();
    Ok(entries
        .filter_map(Result::ok)
        .filter(|entry| entry.depth == 1)
        .map(|entry| entry.path)
        .collect())
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// What is told of the link at `path`, which leads away for the reason
/// `why`, in place of what is there. What the link says is a text from the
/// disk, to be made clean before it is shown.
pub fn link_away(path: &Path, why: Why) -> String {
    match (why, std::fs::read_link(path)) {
        (Why::Elsewhere, Ok(text)) => {
            format!("a link to `{}` that {why}", text.display())
        }
        _ => format!("it {why}"),
    }
}

/// Describes one path, without following a final symbolic link.
pub fn stat(path: &Path) -> Entry {
    stat_in(&Sight::default(), path)
}

/// [`stat`] in `sight`. A link that leads away is a link with an error that
/// says where, and what is there is not looked at.
pub fn stat_in(sight: &Sight, path: &Path) -> Entry {
    let name = path
        .file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned();
    let mut entry = Entry {
        name,
        path: path.to_path_buf(),
        kind: Kind::Other,
        size: None,
        mtime: None,
        error: None,
        is_dir_like: false,
    };
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) => {
            entry.error = Some(entry_error(&e));
            return entry;
        }
    };
    let file_type = meta.file_type();
    let target = if file_type.is_symlink() {
        entry.kind = Kind::Symlink;
        if let Some(why) = sight.entry_leads(path).away() {
            entry.error = Some(EntryError {
                code: 1003,
                message: link_away(path, why),
            });
            return entry;
        }
        match std::fs::metadata(path) {
            Ok(target) => {
                entry.is_dir_like = target.is_dir();
                target
            }
            Err(e) => {
                entry.error = Some(entry_error(&e));
                return entry;
            }
        }
    } else {
        entry.kind = if file_type.is_dir() {
            Kind::Dir
        } else if file_type.is_file() {
            Kind::File
        } else {
            Kind::Other
        };
        entry.is_dir_like = file_type.is_dir();
        meta
    };
    if !target.is_dir() {
        entry.size = Some(target.len());
        entry.mtime = target.modified().ok().map(epoch_seconds);
    }
    entry
}

fn entry_error(e: &io::Error) -> EntryError {
    let code = if e.kind() == io::ErrorKind::NotFound {
        1001
    } else {
        1003
    };
    EntryError {
        code,
        message: e.to_string(),
    }
}

fn epoch_seconds(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

/// Directories first, then by `key`, ties broken by natural name order.
pub fn sort(entries: &mut [Entry], key: SortKey) {
    entries.sort_by(|a, b| {
        b.is_dir_like
            .cmp(&a.is_dir_like)
            .then_with(|| match key {
                SortKey::Name => Ordering::Equal,
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Mtime => a.mtime.cmp(&b.mtime),
                SortKey::Kind => a.kind.rank().cmp(&b.kind.rank()),
            })
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
}

/// Case-insensitive natural order: runs of digits compare by value, so
/// `file2` is before `file10`. Names equal in that order fall back to
/// plain byte order, so the order is total.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a, b);
    while !x.is_empty() && !y.is_empty() {
        let (xd, yd) = (starts_with_digit(x), starts_with_digit(y));
        let ord = if xd && yd {
            let (xn, rest_x) = split_run(x, |c| c.is_ascii_digit());
            let (yn, rest_y) = split_run(y, |c| c.is_ascii_digit());
            x = rest_x;
            y = rest_y;
            compare_numbers(xn, yn)
        } else {
            let (xt, rest_x) = split_run(x, |c| !c.is_ascii_digit());
            let (yt, rest_y) = split_run(y, |c| !c.is_ascii_digit());
            x = rest_x;
            y = rest_y;
            xt.chars()
                .flat_map(char::to_lowercase)
                .cmp(yt.chars().flat_map(char::to_lowercase))
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    x.is_empty()
        .cmp(&y.is_empty())
        .reverse()
        .then_with(|| a.cmp(b))
}

fn starts_with_digit(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

fn split_run(s: &str, pred: impl Fn(char) -> bool) -> (&str, &str) {
    let end = s.find(|c| !pred(c)).unwrap_or(s.len());
    s.split_at(end)
}

fn compare_numbers(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn numbers_sort_by_value() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Less);
    }

    #[test]
    fn case_is_ignored() {
        assert_eq!(natural_cmp("Apple", "banana"), Ordering::Less);
        assert_eq!(natural_cmp("apple", "Banana"), Ordering::Less);
    }

    #[test]
    fn a_prefix_sorts_first() {
        assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
    }

    proptest! {
        #[test]
        fn natural_order_is_total(a in "[a-cA-C0-9 ]{0,8}", b in "[a-cA-C0-9 ]{0,8}", c in "[a-cA-C0-9 ]{0,8}") {
            prop_assert_eq!(natural_cmp(&a, &b), natural_cmp(&b, &a).reverse());
            if natural_cmp(&a, &b) != Ordering::Greater && natural_cmp(&b, &c) != Ordering::Greater {
                prop_assert_ne!(natural_cmp(&a, &c), Ordering::Greater);
            }
            prop_assert_eq!(natural_cmp(&a, &b) == Ordering::Equal, a == b);
        }
    }
}
