//! The session: the registry and every command in it.

use codeless_command::{Error, Registry};
use serde_json::Value;

use codeless_keymap::Key;

use codeless_model::{Document, Location};

use crate::commands::{self, Closed, KeyFeed, Open, Ran, Register};

/// A core instance. `codeless run` builds one per process and drops it
/// on exit; nothing in it outlives the process.
pub struct Session {
    registry: Registry,
}

impl Session {
    /// A session with every core command registered.
    pub fn new() -> Self {
        Self::with_extensions(&[])
    }

    /// A session with every core command and the commands the
    /// `extensions` register. Clients use this for commands that belong
    /// below core in the crate table (`term.*`, which needs
    /// `codeless-term`); the discovery document is built after them, so
    /// they are described and checked like any other command.
    pub fn with_extensions(extensions: &[Register]) -> Self {
        let mut registry = Registry::new();
        commands::register_all(&mut registry, extensions);
        Session { registry }
    }

    /// Runs one command; see [`Registry::dispatch`].
    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        self.registry.dispatch(method, params)
    }

    /// Whether `session.close` has run. The session's owner ends it
    /// after the batch of commands in hand.
    pub fn is_closed(&self) -> bool {
        self.registry
            .state::<Closed>()
            .expect("the session slot is inserted at registration")
            .0
    }

    /// Feeds one key, as typed, to the keymap `keys.feed` uses, and runs
    /// what it resolves to. An event loop calls this for each key, arms
    /// the returned `pending_timeout`, and calls [`key_timeout`] when it
    /// elapses first.
    ///
    /// [`key_timeout`]: Session::key_timeout
    pub fn feed_key(&mut self, key: Key) -> KeyFeed {
        commands::feed_key(&mut self.registry, key)
    }

    /// The pending-sequence timeout elapsed with no further key: runs
    /// the pending binding, if the pending sequence is one.
    pub fn key_timeout(&mut self) -> Vec<Ran> {
        commands::key_timeout(&mut self.registry)
    }

    /// The count and keys typed so far and not yet resolved, as the
    /// keymap displays them (`2`, `2g`, `gg`); empty when nothing is
    /// pending. What a status line shows.
    pub fn pending_keys(&self) -> String {
        commands::pending(&self.registry)
    }

    /// The current document, as `doc.open` holds it; `None` when no
    /// document is open. What a client shows: it never reads the file
    /// again.
    pub fn current_document(&self) -> Option<&Document> {
        self.open().current()
    }

    /// The current location, or `None` when no document is open.
    pub fn current_location(&self) -> Option<&Location> {
        self.open().location()
    }

    /// Raised each time a command moves the current location (the
    /// `generation` of `session.info`); a client that sees it change
    /// shows the current document at the location.
    pub fn generation(&self) -> u64 {
        self.open().generation()
    }

    fn open(&self) -> &Open {
        self.registry
            .state::<Open>()
            .expect("the session slot is inserted at registration")
    }

    /// A client's own state slot, for changing between dispatches (the
    /// view's size, say). `None` when no extension inserted it.
    pub fn state_mut<S: 'static>(&mut self) -> Option<&mut S> {
        self.registry.state_mut()
    }

    /// The registry, for introspection.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
