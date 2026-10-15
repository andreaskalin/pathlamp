//! Reloading open documents when their files change.
//!
//! The [`Watch`] slot holds the file watcher, which exists only once a
//! change poster has been set ([`Session::set_change_poster`]): a session
//! with no poster (`codeless run`, the unit tests) watches nothing and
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

use std::collections::HashSet;
use std::path::Path;

use codeless_fs::Watcher;
use codeless_model::DocumentKind;

/// What is called with the path of a changed document.
type Poster = Box<dyn Fn(String) + Send>;

/// The file watcher of a session.
#[derive(Default)]
pub(crate) struct Watch {
    /// Set by `set_change_poster`, taken by the watcher once it starts.
    poster: Option<Poster>,
    /// Started on the first file watched after the poster was set.
    watcher: Option<Watcher>,
    /// The files the watcher watches.
    watched: HashSet<String>,
}

impl Watch {
    /// Sets the poster, replacing an earlier one and its watcher; the
    /// next [`sync`](Watch::sync) watches the open files again.
    pub(crate) fn set_poster(&mut self, poster: Poster) {
        self.watcher = None;
        self.watched.clear();
        self.poster = Some(poster);
    }

    /// Whether a poster is set, so that there is something to keep in
    /// step with the open documents.
    pub(crate) fn is_active(&self) -> bool {
        self.poster.is_some() || self.watcher.is_some()
    }

    /// Makes the watched files those of `open`, the open set as
    /// (path, kind): a file document that entered it is watched, one
    /// that left it is not. Called after every command, so it holds
    /// however a document got in or out. Nothing without a poster. A
    /// file that cannot be watched is shown without live reload.
    pub(crate) fn sync(&mut self, open: &[(String, DocumentKind)]) {
        let files: HashSet<&str> = open
            .iter()
            .filter(|(path, kind)| has_file(path, *kind))
            .map(|(path, _)| path.as_str())
            .collect();
        if files.len() == self.watched.len() && files.iter().all(|f| self.watched.contains(*f)) {
            return;
        }
        if self.watcher.is_none()
            && !files.is_empty()
            && let Some(poster) = self.poster.take()
        {
            self.watcher = Watcher::new(move |changed| {
                for path in changed {
                    poster(path.to_string_lossy().into_owned());
                }
            })
            .ok();
        }
        let Some(watcher) = &mut self.watcher else {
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
            if !self.watched.contains(path) && watcher.watch(Path::new(path)).is_ok() {
                self.watched.insert(path.to_owned());
            }
        }
    }
}

/// Whether a document of `kind` at `path` is a file on disk that
/// `doc.reload` can read again.
pub(crate) fn has_file(path: &str, kind: DocumentKind) -> bool {
    path != "-"
        && !matches!(
            kind,
            DocumentKind::Directory | DocumentKind::Results | DocumentKind::Help
        )
}
