//! The change marks of a file's lines, from the hunks of its diff
//! against `HEAD`, for the gutter of the file's normal view.

use crate::diff::{Hunk, LineKind};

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
///
/// Each change (a run of removed and added lines with no context line
/// between) is marked on its own: its first min(removed, added) added
/// lines `changed`, the rest `added`, and a surplus of removed lines
/// one `removed` mark on the line that follows the change (the last
/// line past the end of the file). A line has at most one mark: a
/// `removed` mark yields to a line already marked.
pub fn marks(hunks: &[Hunk], lines: usize) -> Vec<Mark> {
    let mut found: Vec<Mark> = Vec::new();
    for hunk in hunks {
        // The new file's lines before the hunk, by git's convention: a
        // side of length 0 starts at the line before the empty range.
        let mut new = if hunk.new_len > 0 {
            hunk.new_start.saturating_sub(1)
        } else {
            hunk.new_start
        };
        let mut change = (0, 0);
        for line in &hunk.lines {
            match line.kind {
                LineKind::Context => {
                    new = mark_change(&mut found, new, change, lines);
                    change = (0, 0);
                    new += 1;
                }
                LineKind::Removed => change.0 += 1,
                LineKind::Added => change.1 += 1,
            }
        }
        mark_change(&mut found, new, change, lines);
    }
    found.sort_by_key(|mark| mark.line);
    found
}

/// Marks one change of `removed` and `added` lines that follows `new`
/// lines of the new file; gives the new file's lines after it.
fn mark_change(
    found: &mut Vec<Mark>,
    new: usize,
    (removed, added): (usize, usize),
    lines: usize,
) -> usize {
    for k in 0..added {
        let line = new + 1 + k;
        if line > lines {
            break;
        }
        let kind = if k < removed {
            MarkKind::Changed
        } else {
            MarkKind::Added
        };
        found.retain(|mark| mark.line != line);
        found.push(Mark { line, kind });
    }
    let after = new + added;
    if removed > added && lines > 0 {
        let line = (after + 1).min(lines);
        if !found.iter().any(|mark| mark.line == line) {
            found.push(Mark {
                line,
                kind: MarkKind::Removed,
            });
        }
    }
    after
}

/// `marks` as runs of consecutive lines of one kind, in line order.
pub fn runs(marks: &[Mark]) -> Vec<Run> {
    let mut grouped: Vec<Run> = Vec::new();
    for mark in marks {
        match grouped.last_mut() {
            Some(run) if run.kind == mark.kind && run.end + 1 == mark.line => run.end = mark.line,
            _ => grouped.push(Run {
                start: mark.line,
                end: mark.line,
                kind: mark.kind,
            }),
        }
    }
    grouped
}
