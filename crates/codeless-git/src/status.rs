//! Parsing `git status --porcelain=v1 -z --branch` output into the
//! changed files of a work tree.

/// What a changed file's two status columns say, in one word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

/// One changed file, as git lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The first status column: the index against `HEAD`.
    pub index: char,
    /// The second status column: the work tree against the index.
    pub worktree: char,
    /// The path relative to the repository's root, as git wrote it;
    /// for a rename or a copy, the new path.
    pub path: String,
    /// For a rename or a copy, the path it came from.
    pub old_path: Option<String>,
}

impl Entry {
    /// What the two columns say, in one word.
    pub fn change(&self) -> Change {
        let (index, worktree) = (self.index, self.worktree);
        let either = |c: char| index == c || worktree == c;
        if index == '?' {
            Change::Untracked
        } else if either('U')
            || (index == 'A' && worktree == 'A')
            || (index == 'D' && worktree == 'D')
        {
            Change::Conflicted
        } else if either('R') {
            Change::Renamed
        } else if index == 'A' || index == 'C' {
            Change::Added
        } else if either('D') {
            Change::Deleted
        } else {
            Change::Modified
        }
    }

    /// Whether the index holds a change against `HEAD`.
    pub fn staged(&self) -> bool {
        self.index != ' ' && self.index != '?'
    }

    /// Whether the work tree holds a change that is not in the index.
    pub fn unstaged(&self) -> bool {
        self.worktree != ' ' || self.index == '?'
    }
}

/// What `git status --porcelain=v1 -z --branch` says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// The branch has no commit yet: `HEAD` names nothing.
    pub unborn: bool,
    /// The changed files, in git's order.
    pub entries: Vec<Entry>,
}

/// The status in `output`, git's `--porcelain=v1 -z` records, with or
/// without the `--branch` header record first.
///
/// Only whole records are read: output cut short loses its last,
/// unfinished record, and a rename whose old path was cut with it.
pub fn parse_porcelain(output: &[u8]) -> Status {
    let mut records = output.split(|&b| b == 0).collect::<Vec<_>>();
    // What follows the last NUL is no whole record (empty, when the
    // output ends as git ends it).
    records.pop();
    let mut records = records.into_iter().peekable();
    let mut status = Status::default();
    if let Some(header) = records.peek().and_then(|r| r.strip_prefix(b"## ")) {
        status.unborn = header.starts_with(b"No commits yet on ");
        records.next();
    }
    while let Some(record) = records.next() {
        let [index, worktree, b' ', path @ ..] = record else {
            continue;
        };
        let (index, worktree) = (*index as char, *worktree as char);
        let old_path = if matches!(index, 'R' | 'C') || matches!(worktree, 'R' | 'C') {
            match records.next() {
                Some(old) => Some(String::from_utf8_lossy(old).into_owned()),
                None => break,
            }
        } else {
            None
        };
        status.entries.push(Entry {
            index,
            worktree,
            path: String::from_utf8_lossy(path).into_owned(),
            old_path,
        });
    }
    status
}
