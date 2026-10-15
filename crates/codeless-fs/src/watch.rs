//! Watching files for changes, debounced.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long the watcher collects after the first event before it reports.
pub const DEBOUNCE: Duration = Duration::from_millis(100);

/// Groups timestamped change events (time since some origin, in order)
/// into reports: a batch starts at its first event and takes every event
/// strictly less than `window` after it; the next event starts a new
/// batch. Each batch holds the distinct paths, in order of first event.
pub fn coalesce(events: &[(Duration, PathBuf)], window: Duration) -> Vec<Vec<PathBuf>> {
    let _ = (events, window);
    Vec::new()
}

/// Reports changes to the files it watches.
pub struct Watcher {}

impl Watcher {
    /// A watcher that calls `on_change` from a thread of its own, once per
    /// debounce window, with the distinct paths that changed.
    pub fn new(on_change: impl Fn(Vec<PathBuf>) + Send + 'static) -> io::Result<Watcher> {
        let _ = on_change;
        Ok(Watcher {})
    }

    /// Watches the file `path`, which need not exist yet.
    pub fn watch(&mut self, path: &Path) -> io::Result<()> {
        let _ = path;
        Ok(())
    }

    /// Stops watching `path`.
    pub fn unwatch(&mut self, path: &Path) {
        let _ = path;
    }
}
