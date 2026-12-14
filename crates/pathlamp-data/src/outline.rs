//! The outline of a data document: the keys of a JSON text and the
//! elements of an XML text, by depth.

use crate::Kind;

/// One entry of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The depth, from 1.
    pub level: u8,
    /// The key as written (without its quotes, not unescaped), `[n]`
    /// for an object or array that is an element of an array, the
    /// element's name for XML, or `… N more`.
    pub name: String,
    /// The byte offset of the start of the key or of the element.
    pub offset: usize,
}

/// The entries of `text` of `kind` down to `depth`; none for JSON
/// Lines and for text that is not valid.
pub fn outline(text: &str, kind: Kind, depth: u8) -> Vec<Entry> {
    let _ = (text, kind, depth);
    Vec::new()
}
