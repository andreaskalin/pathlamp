//! What a file's `.editorconfig` files say about showing it.

use std::path::Path;

/// The EditorConfig properties codeless reads for one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EditorConfig {
    /// The columns between tab stops, 1 to 16.
    pub tab_width: Option<u8>,
    /// Whether the file is declared to be ISO 8859-1 (`charset = latin1`).
    pub latin1: bool,
}

/// The properties the `.editorconfig` files above `path` give it.
pub fn editorconfig(_path: &Path) -> EditorConfig {
    EditorConfig::default()
}
