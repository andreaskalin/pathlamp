//! Paths in prose: the scan for candidates and the weave of verified
//! links into a parsed document. Pure; the verification that a
//! candidate names a file is the caller's.

use codeless_model::Document;

/// A path-like token of a markdown document's `text` and `code` spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Byte offsets in the document's text, `end` exclusive.
    pub start: usize,
    pub end: usize,
    /// The token as written, with the surrounding punctuation stripped.
    pub path: String,
}

/// A candidate that was verified: what [`weave`] puts in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub target: String,
}

/// The candidates of a `markdown` document, in document order.
pub fn candidates(_document: &Document) -> Vec<Candidate> {
    Vec::new()
}

/// Puts a link of kind `implicit-path` on a span of its own for each of
/// `found`.
pub fn weave(_document: &mut Document, _found: &[Found]) {}
