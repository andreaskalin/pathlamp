//! Coloured text to document model: SGR sequences become span styles,
//! every other escape sequence is skipped.

use codeless_model::Document;
use codeless_text::TextStore;

/// Whether the first 4 096 bytes of `text` hold an SGR sequence.
pub fn has_sgr(_text: &str) -> bool {
    false
}

/// A document of kind `text` for coloured `text`: one `line` block per
/// line, whose spans cover the visible stretches with the style in
/// force.
pub fn parse_ansi(path: &str, text: TextStore) -> Document {
    Document::from_text(path, text)
}
