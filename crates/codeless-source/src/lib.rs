//! Source files to document model, and language detection.
//!
//! [`detect_language`] names the language of a file from its path and
//! text, [`is_source`] says whether a file opens as a `source` document
//! rather than a `text` one, and [`parse`] turns the text into that
//! document. This crate is pure: it does no I/O.
//!
//! # Language names
//!
//! A name is lower case. For the languages the highlighter knows (`rust`,
//! `python`, `javascript`, `typescript`, `shell`, `c`, `cpp`, `go`,
//! `ruby`, `java`, `json`, `toml`, `yaml`, `html`, `css`, `sql`, `diff`)
//! it is the highlighter's own canonical id. The other names (`php`,
//! `dockerfile`, `makefile`, ...) are the common name of the language, which
//! the highlighter may or may not know.
//!
//! # Lines
//!
//! A block's `source` range covers the line's text without its
//! terminator, as for a `text` document; the terminators lie between the
//! ranges.

mod detect;

use codeless_model::Document;
use codeless_text::TextStore;

pub use detect::{detect_language, is_source};

/// A document of kind `source` for `text`.
pub fn parse(path: &str, text: TextStore) -> Document {
    Document::from_text(path, text)
}
