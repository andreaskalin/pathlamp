//! `user.open_editor`: the current document in the reader's editor.

use std::ffi::OsString;

/// Looks up an environment variable.
pub type Lookup = Box<dyn Fn(&str) -> Option<OsString> + Send>;

/// The slot for the lookup of `VISUAL` and `EDITOR`.
pub struct EditorEnv(Lookup);

impl EditorEnv {
    /// Makes `lookup` the one the command reads the variables through.
    pub fn install(&mut self, lookup: Lookup) {
        self.0 = lookup;
    }
}
