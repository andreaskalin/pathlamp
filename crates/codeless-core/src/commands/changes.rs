//! `user.changes`: the change feed. Stub: the seam's names and the
//! command's registration only; the change-feed story implements them.

use std::io;
use std::path::Path;

use codeless_command::{CommandSpec, Error, Layer, NoParams, RegisterError, Registry, Stability};
use codeless_fs::Change;
use serde_json::Value;

/// What the tree watcher calls, from its own thread, once per window
/// with the files that changed.
pub type ChangeSink = Box<dyn Fn(Vec<Change>) + Send>;

/// What the session needs of a tree watcher: the seam where a test
/// replaces the system's watcher. Dropping it ends the watch.
pub trait TreeWatch: Send {
    /// True until the first walk of the tree has ended.
    fn is_scanning(&self) -> bool;
    /// Why part of the tree is not watched, if so.
    fn unwatched(&self) -> Option<String>;
}

/// Starts a tree watcher on a root that calls the sink it is given, or
/// says why the root cannot be watched.
pub type TreeWatcherFactory =
    Box<dyn FnMut(&Path, ChangeSink) -> io::Result<Box<dyn TreeWatch>> + Send>;

/// Registers `user.changes`. Stub: it answers with an error.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "user.changes",
            Layer::Session,
            Stability::Unstable,
            "Stub: not implemented yet.",
        ),
        |_: NoParams| -> Result<Value, Error> {
            Err(Error::internal(
                "changes.stub",
                "user.changes is not implemented yet",
            ))
        },
    )
}
