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
mod table;

use codeless_model::{Document, DocumentKind, Span, SpanKind};
use codeless_text::TextStore;

pub use detect::{detect_language, is_source};
pub use table::{is_table, parse_table};

/// A document of kind `source` for `text`: one `line` block per line,
/// each non-empty line holding one `token` span with no class that covers
/// the line's text. A line longer than `long_line_threshold` bytes
/// (without its terminator) has its block `guarded`; it keeps its one
/// span. The document's `language` is the one [`detect_language`] names
/// for `path` and `text`, if any.
pub fn parse(path: &str, text: TextStore, long_line_threshold: usize) -> Document {
    let language = detect_language(path, text.text());
    let mut document = Document::from_text(path, text);
    document.kind = DocumentKind::Source;
    document.language = language.map(str::to_owned);
    for (i, block) in document.blocks.iter_mut().enumerate() {
        let line = document.text.line_text(i + 1).unwrap_or_default();
        block.guarded = line.len() > long_line_threshold;
        if !line.is_empty() {
            block
                .spans
                .push(Span::new(SpanKind::Token, block.source, line));
        }
    }
    document
}
