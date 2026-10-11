//! Source files to document model, and language detection.
//!
//! [`detect_language`] names the language of a file from its path and
//! text, [`is_source`] says whether a file opens as a `source` document
//! rather than a `text` one, and [`parse`] turns the text into that
//! document. This crate is pure: it does no I/O.

use codeless_model::Document;
use codeless_text::TextStore;

/// The lower-case language name of the file `path` with content `text`,
/// or `None` when nothing recognises it.
pub fn detect_language(_path: &str, _text: &str) -> Option<&'static str> {
    None
}

/// Whether a file opens as a `source` document: it has a detected
/// language, or an extension that is not a prose one.
pub fn is_source(_path: &str, _text: &str) -> bool {
    false
}

/// A document of kind `source` for `text`.
pub fn parse(path: &str, text: TextStore) -> Document {
    Document::from_text(path, text)
}
