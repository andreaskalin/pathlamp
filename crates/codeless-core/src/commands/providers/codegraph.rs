//! The provider `codegraph`: a `.codegraph/` directory in the project
//! root and a `codegraph` program on `PATH`.

use std::path::Path;
use std::sync::Arc;

use codeless_index::Provider;

/// The `codegraph` program of each project asked about.
#[derive(Default)]
pub(super) struct Codegraph;

impl Codegraph {
    /// The provider of the canonical `root`, if it has a `.codegraph/`
    /// directory and the program is found.
    pub(super) fn of(&mut self, root: &Path) -> Option<Arc<dyn Provider>> {
        let _ = root;
        None
    }
}
