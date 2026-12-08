//! Parsing `git diff` and `git show` output into hunks and file
//! sections, and building `diff` documents from it.

use codeless_model::Document;

/// What a line of a hunk is, by its marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// `+`: a line of the new side only.
    Added,
    /// `-`: a line of the old side only.
    Removed,
    /// A space: a line of both sides.
    Context,
}

/// One line of a hunk: its kind and its text, without the marker and
/// without the line feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HunkLine {
    pub kind: LineKind,
    pub text: String,
}

/// One hunk: where it starts and how long it is on each side, as its
/// `@@` line says, and its lines in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
    pub lines: Vec<HunkLine>,
}

/// One file's part of a diff: from its `diff --git` line to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The lines before the first hunk (`diff --git`, `index`, `---`,
    /// `+++`, `rename from`, `Binary files ... differ`, ...), without
    /// their line feeds.
    pub header: Vec<String>,
    pub hunks: Vec<Hunk>,
}

/// The hunks of `text`, git's unified diff output, in order.
pub fn parse(_text: &str) -> Vec<Hunk> {
    todo!("diff-document: parse")
}

/// The file sections of `text`, in order.
pub fn sections(_text: &str) -> Vec<Section> {
    todo!("diff-document: sections")
}

/// The `diff` document `git:diff:<path>` of `text`, git's unified diff
/// output for the file `path`, whose hunks are `hunks`.
pub fn diff_document(_path: &str, _text: &str, _hunks: &[Hunk]) -> Document {
    todo!("diff-document: diff_document")
}

/// The `diff` document `git:diff:<path>` of a file that is all new:
/// `text`, the file's text, as one hunk of added lines.
pub fn diff_document_added(_path: &str, _text: &str) -> Document {
    todo!("diff-document: diff_document_added")
}
