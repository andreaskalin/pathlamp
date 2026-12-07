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
        todo!()
    }

    /// Whether the index holds a change against `HEAD`.
    pub fn staged(&self) -> bool {
        todo!()
    }

    /// Whether the work tree holds a change that is not in the index.
    pub fn unstaged(&self) -> bool {
        todo!()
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
pub fn parse_porcelain(_output: &[u8]) -> Status {
    todo!()
}
