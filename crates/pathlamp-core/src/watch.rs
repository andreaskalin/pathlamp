//! Reloading open documents when their files change.
//!
//! The [`Watch`] slot holds the file watcher, which exists only once a
//! change poster has been set ([`Session::set_change_poster`]): a session
//! with no poster (`pathlamp run`, the unit tests) watches nothing and
//! starts no thread. The watched files are kept equal to the file
//! documents in the open set by [`Watch::sync`], which the session
//! calls after every command, so a document is watched however it was
//! opened and unwatched however it left. The watcher runs on a thread
//! of its own and only calls the poster, with the path of an open
//! document whose file changed; the main loop turns that into a
//! `doc.reload`, so a change on disk and a script's `doc.reload` take
//! the same path and fire the same event.
//!
//! [`Session::set_change_poster`]: crate::Session::set_change_poster

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

use pathlamp_fs::{Read, Watcher};
use pathlamp_model::DocumentKind;

/// What is called with the path of a changed document.
type Poster = crate::stream::Poster;

/// What the session needs of a file watcher: the seam where a test
/// replaces the system's watcher by one that fails.
pub trait FileWatcher: Send {
    /// Starts watching the file at `path`.
    fn watch(&mut self, path: &Path) -> io::Result<()>;
    /// Starts watching the file at `path`, whose content was read when
    /// the file looked like `read.stamp` (and, for a racy read, had the
    /// hash `read.hash`): a change since then is reported. `None`: the read is not known, and the
    /// watcher takes the stamp itself.
    fn watch_as_read(&mut self, path: &Path, read: Option<Read>) -> io::Result<()> {
        let _ = read;
        self.watch(path)
    }
    /// Stops watching the file at `path`.
    fn unwatch(&mut self, path: &Path);
}

impl FileWatcher for Watcher {
    fn watch(&mut self, path: &Path) -> io::Result<()> {
        Watcher::watch(self, path)
    }

    fn watch_as_read(&mut self, path: &Path, read: Option<Read>) -> io::Result<()> {
        match read {
            Some(read) => Watcher::watch_as_read(self, path, read),
            None => Watcher::watch(self, path),
        }
    }

    fn unwatch(&mut self, path: &Path) {
        Watcher::unwatch(self, path);
    }
}

/// Starts a watcher that calls the poster it is given, or says why it
/// cannot.
pub type WatcherFactory = Box<dyn FnMut(Poster) -> io::Result<Box<dyn FileWatcher>> + Send>;

/// The system's watcher.
fn system_watcher(poster: Poster) -> io::Result<Box<dyn FileWatcher>> {
    let watcher = Watcher::new(move |changed| {
        for path in changed {
            poster(path.to_string_lossy().into_owned());
        }
    })?;
    Ok(Box::new(watcher))
}

/// The file watcher of a session.
pub(crate) struct Watch {
    /// Set by `set_change_poster`; kept, for a watcher that failed to
    /// start is started again.
    poster: Option<Poster>,
    /// Starts the watcher on the first file watched after the poster was set.
    factory: WatcherFactory,
    watcher: Option<Box<dyn FileWatcher>>,
    /// The files the watcher watches.
    watched: HashSet<String>,
    /// The open files that are not watched, with the reason.
    failures: HashMap<String, String>,
    /// What each open file looked like just before its content was read
    /// (`doc.open`, `doc.reload`): the watch compares with it.
    reads: HashMap<String, Read>,
}

impl Default for Watch {
    fn default() -> Self {
        Watch {
            poster: None,
            factory: Box::new(system_watcher),
            watcher: None,
            watched: HashSet::new(),
            failures: HashMap::new(),
            reads: HashMap::new(),
        }
    }
}

impl Watch {
    /// Sets the poster, replacing an earlier one and its watcher; the
    /// next [`sync`](Watch::sync) watches the open files again.
    pub(crate) fn set_poster(&mut self, poster: Poster) {
        self.watcher = None;
        self.watched.clear();
        self.failures.clear();
        self.poster = Some(poster);
    }

    /// Replaces what starts the watcher.
    pub(crate) fn set_factory(&mut self, factory: WatcherFactory) {
        self.watcher = None;
        self.watched.clear();
        self.failures.clear();
        self.factory = factory;
    }

    /// Whether a poster is set, so that there is something to keep in
    /// step with the open documents.
    pub(crate) fn is_active(&self) -> bool {
        self.poster.is_some()
    }

    /// Records that the content of the open file `path` was read when the
    /// file looked like `read`; the watch of it compares with that.
    /// Nothing is kept without a poster, for nothing is watched.
    pub(crate) fn note_read(&mut self, path: &str, read: Read) {
        if self.is_active() {
            self.reads.insert(path.to_owned(), read);
        }
    }

    /// Whether the file watcher watches the open file `path`.
    pub(crate) fn is_watched(&self, path: &str) -> bool {
        self.watched.contains(path)
    }

    /// Why the open file `path` is not watched; `None` when it is
    /// watched, or is not a file that can be.
    pub(crate) fn failure(&self, path: &str) -> Option<&str> {
        self.failures.get(path).map(String::as_str)
    }

    /// Makes the watched files those of `open`, the open set as
    /// (path, kind): a file document that entered it is watched, one
    /// that left it is not. Called after every command, so it holds
    /// however a document got in or out. Nothing without a poster. A
    /// file that cannot be watched is shown without live reload, and
    /// the reason is kept ([`failure`](Watch::failure)); every call
    /// tries again, for the watches may be free by then.
    pub(crate) fn sync(&mut self, open: &[(String, DocumentKind)]) {
        let files: HashSet<&str> = open
            .iter()
            .filter(|(path, kind)| has_file(path, *kind))
            .map(|(path, _)| path.as_str())
            .collect();
        self.failures
            .retain(|path, _| files.contains(path.as_str()));
        self.reads.retain(|path, _| files.contains(path.as_str()));
        if files.len() == self.watched.len() && files.iter().all(|f| self.watched.contains(*f)) {
            return;
        }
        let mut start_failure = None;
        if self.watcher.is_none()
            && !files.is_empty()
            && let Some(poster) = &self.poster
        {
            match (self.factory)(poster.clone()) {
                Ok(watcher) => self.watcher = Some(watcher),
                Err(error) => start_failure = Some(reason(&error)),
            }
        }
        let Some(watcher) = &mut self.watcher else {
            if let Some(why) = start_failure {
                for path in files {
                    self.failures.insert(path.to_owned(), why.clone());
                }
            }
            return;
        };
        self.watched.retain(|path| {
            let keep = files.contains(path.as_str());
            if !keep {
                watcher.unwatch(Path::new(path));
            }
            keep
        });
        for path in files {
            if self.watched.contains(path) {
                continue;
            }
            match watcher.watch_as_read(Path::new(path), self.reads.get(path).cloned()) {
                Ok(()) => {
                    self.watched.insert(path.to_owned());
                    self.failures.remove(path);
                }
                Err(error) => {
                    self.failures.insert(path.to_owned(), reason(&error));
                }
            }
        }
    }
}

/// The reason a watch failed, as the error says it.
fn reason(error: &io::Error) -> String {
    error.to_string()
}

/// Whether a document of `kind` at `path` is a file on disk that
/// `doc.reload` can read again: not standard input, a directory, a list
/// or the help, nor a document a git command made (`git:show:<id>`,
/// `git:blame:<path>`, `git:diff:<path>`), whatever its kind.
pub(crate) fn has_file(path: &str, kind: DocumentKind) -> bool {
    path != "-"
        && !path.starts_with("git:")
        && !matches!(
            kind,
            DocumentKind::Directory
                | DocumentKind::Results
                | DocumentKind::Help
                | DocumentKind::Blame
                | DocumentKind::Diff
        )
}
