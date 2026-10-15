//! Reloading open documents when their files change.
//!
//! The [`Watch`] slot holds the file watcher, which exists only once a
//! change poster has been set ([`Session::set_change_poster`]): a session
//! with no poster (`codeless run`, the unit tests) watches nothing and
//! starts no thread. `doc.open` of a file watches it, `doc.close`
//! stops. The watcher runs on a thread of its own and only calls the
//! poster, with the path of an open document whose file changed; the
//! main loop turns that into a `doc.reload`, so a change on disk and a
//! script's `doc.reload` take the same path and fire the same event.
//!
//! [`Session::set_change_poster`]: crate::Session::set_change_poster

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
}

impl Watch {
    /// Sets the poster, replacing an earlier one and its watcher; no
    /// file is watched until [`watch`](Watch::watch) is called for it.
    pub(crate) fn set_poster(&mut self, poster: Poster) {
        self.watcher = None;
        self.poster = Some(poster);
    }

    /// Watches the file of a document of `kind` at `path`, if a poster
    /// is set and the document has a file. A file that cannot be
    /// watched is shown as it is, without live reload.
    pub(crate) fn watch(&mut self, path: &str, kind: DocumentKind) {
        if !has_file(path, kind) {
            return;
        }
        if self.watcher.is_none()
            && let Some(poster) = self.poster.take()
        {
            self.watcher = Watcher::new(move |changed| {
                for path in changed {
                    poster(path.to_string_lossy().into_owned());
                }
            })
            .ok();
        }
        if let Some(watcher) = &mut self.watcher {
            let _ = watcher.watch(Path::new(path));
        }
    }

    /// Stops watching the document at `path`.
    pub(crate) fn unwatch(&mut self, path: &str) {
        if let Some(watcher) = &mut self.watcher {
            watcher.unwatch(Path::new(path));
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
