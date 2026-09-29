//! The session: the registry and every command in it.

use codeless_command::{Error, Registry};
use serde_json::Value;

use crate::commands::{self, Register};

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
