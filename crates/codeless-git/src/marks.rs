//! The change marks of a file's lines, from the hunks of its diff
//! against `HEAD`, for the gutter of the file's normal view.

use crate::diff::Hunk;

/// What a mark says about its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    /// A line of the new file only.
    Added,
    /// A line of both sides, but different.
    Changed,
    /// Lines of the old file only were removed before this line.
    Removed,
}

/// The mark of one line of the new file, numbered from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub line: usize,
    pub kind: MarkKind,
}

/// The marks of the lines `start` to `end`, both included, all of one
/// kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub kind: MarkKind,
}

/// The marks of a file of `lines` lines whose diff against `HEAD` has
/// `hunks`, in line order.
pub fn marks(_hunks: &[Hunk], _lines: usize) -> Vec<Mark> {
    Vec::new()
}

/// `marks` as runs of consecutive lines of one kind, in line order.
pub fn runs(_marks: &[Mark]) -> Vec<Run> {
    Vec::new()
}
