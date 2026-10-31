//! The editor `user.open_editor` runs, and the arguments that open it
//! at a line and column: the table of editors (`editors.toml`, shipped
//! in the binary, with a user file over it) and the choice between
//! `$VISUAL`, `$EDITOR` and the option `editor.command`.

use crate::declare::Issue;

/// The shipped table, as data.
pub const SHIPPED: &str = include_str!("../editors.toml");

/// One row of the table: the editors it positions, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// The program names, without a directory or `.exe`.
    pub names: Vec<String>,
    /// The arguments added after the editor's own words, with
    /// `{file}`, `{line}` and `{col}` to replace.
    pub args: Vec<String>,
    /// The flag that keeps a GUI editor in the foreground, for the
    /// documentation; never added.
    pub wait: Option<String>,
    /// Whether the form was confirmed from the editor's own help,
    /// manual or documentation.
    pub verified: bool,
}

/// The editors and the arguments for the ones it does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorTable {
    fallback: Vec<String>,
    editors: Vec<Editor>,
}

impl Default for EditorTable {
    fn default() -> Self {
        Self::shipped()
    }
}

impl EditorTable {
    /// The table shipped in the binary.
    pub fn shipped() -> EditorTable {
        todo!()
    }

    /// Puts the user's table `text` over this one.
    pub fn replace(&mut self, _text: &str) -> Result<(), Issue> {
        todo!()
    }

    /// The editor's words, then the arguments that open `file` at
    /// `line` and `col`.
    pub fn argv(&self, _words: &[String], _file: &str, _line: usize, _col: usize) -> Vec<String> {
        todo!()
    }

    /// The rows, in order.
    pub fn editors(&self) -> &[Editor] {
        &self.editors
    }

    /// The table as a markdown table, for the documentation.
    pub fn markdown(&self) -> String {
        todo!()
    }
}

/// The words of the editor to run: `visual`, else `editor`, else
/// `configured`, the first that holds more than whitespace.
pub fn choose(
    _visual: Option<&str>,
    _editor: Option<&str>,
    _configured: &str,
) -> Option<Vec<String>> {
    todo!()
}
