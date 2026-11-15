//! Parsing `git blame --incremental` output into a `blame` document.

use codeless_model::Document;
use codeless_text::TextStore;
use std::fmt;

/// What kind of commit a blamed range belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitKind {
    /// An ordinary commit.
    Normal,
    /// A boundary commit: git marked it `boundary` (a root commit, or
    /// where `git blame` was told to stop).
    Boundary,
    /// Not committed yet: git's all-zero id.
    Uncommitted,
}

/// A run of consecutive result lines that one commit is to blame for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameRange {
    /// The commit's full id.
    pub commit: String,
    pub kind: CommitKind,
    /// First line of the range in the blamed file, 1-based.
    pub start_line: usize,
    pub line_count: usize,
    pub author: String,
    pub author_mail: String,
    /// Seconds since the epoch.
    pub author_time: i64,
    /// Minutes east of UTC.
    pub author_zone: i32,
    pub committer_time: i64,
    pub summary: String,
    /// The commit's parent that the lines come from: its id and the
    /// file's path there.
    pub previous: Option<(String, String)>,
}

/// Input that is not `git blame --incremental` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// The line of the input, 1-based.
    pub line: usize,
    /// That line's text.
    pub text: String,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "blame output line {}: {}: {:?}", self.line, self.message, self.text)
    }
}

impl std::error::Error for ParseError {}

/// Parse what `git blame --incremental` wrote to stdout: the ranges
/// sorted by their first line.
pub fn parse_incremental(_output: &[u8]) -> Result<Vec<BlameRange>, ParseError> {
    todo!()
}

/// The `blame` document of `file_text` annotated with `ranges`: one
/// `line` block per line, whose text is `<id> <author> <date> │ <line>`.
pub fn blame_document(_path: &str, _file_text: &TextStore, _ranges: &[BlameRange]) -> Document {
    todo!()
}
