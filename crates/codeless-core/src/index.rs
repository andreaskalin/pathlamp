//! The session's symbol index.

use std::path::PathBuf;
use std::sync::Arc;

use codeless_index::SymbolSource;

/// The session's indexing: where its cache is and which source reads
/// the files.
#[derive(Default)]
pub(crate) struct Indexing {
    cache_dir: Option<Option<PathBuf>>,
    source: Option<Arc<dyn SymbolSource>>,
}

impl Indexing {
    pub(crate) fn set_cache_dir(&mut self, cache_dir: Option<PathBuf>) {
        self.cache_dir = Some(cache_dir);
    }

    pub(crate) fn set_source(&mut self, source: Arc<dyn SymbolSource>) {
        self.source = Some(source);
    }
}
