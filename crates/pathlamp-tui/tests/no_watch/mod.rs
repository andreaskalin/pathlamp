//! A session that watches no file, for a test that compares screens
//! taken at different moments. The system's watcher may report the
//! writing of a file the test made just before opening it (macOS's
//! FSEvents does, late), and the reload that follows puts `reloaded`
//! on the status line between the two screens.

use std::io;
use std::path::Path;

use pathlamp_core::{FileWatcher, Session};

struct NoWatch;

impl FileWatcher for NoWatch {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// Makes `session` watch nothing, saying it does.
pub fn unwatched(session: &mut Session) {
    session.set_watcher_factory(Box::new(|_| Ok(Box::new(NoWatch))));
}
