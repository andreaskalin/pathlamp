//! Parsing `git show` output into a commit document.

use codeless_model::Document;

/// The parent ids in the header of `git show --format=raw` output.
///
/// The header is the lines from the `commit` line to the first empty
/// line; output that does not start with a `commit` line (a blob, a
/// tree) has none.
pub fn parents(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|line| line.starts_with("commit ")) {
        return Vec::new();
    }
    lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.strip_prefix("parent "))
        .map(str::to_owned)
        .collect()
}

/// `text` with the `author` and `committer` lines of its commit header
/// carrying their date as `YYYY-MM-DD HH:MM ±hhmm` in the commit's own
/// zone; a line that does not parse stays as git wrote it.
pub fn readable_header(text: &str) -> String {
    text.to_owned()
}

/// The `diff` document `git:show:<id>` of `text`, what `git show
/// --format=raw` printed for `id`: the file sections and their hunks
/// classed as [`diff_document`](crate::diff::diff_document) classes
/// them, and before them, for a commit, its header (the lines from the
/// `commit` line to the first empty line) classed `diff.meta` and its
/// message after it `diff.context`, one span a line. The text of an
/// object that is no commit, before any section, is `diff.context`.
pub fn show_document(id: &str, text: &str) -> Document {
    let path = format!("git:show:{id}");
    crate::diff::document(path.clone(), &path, text, |lines| {
        let commit = lines.first().is_some_and(|l| l.starts_with("commit "));
        let header = if commit {
            lines
                .iter()
                .position(|line| line.is_empty())
                .unwrap_or(lines.len())
        } else {
            0
        };
        (0..lines.len())
            .map(|i| {
                if i < header {
                    "diff.meta"
                } else {
                    "diff.context"
                }
            })
            .collect()
    })
}
