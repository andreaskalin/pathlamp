//! The session: the registry and every command in it.

use codeless_command::{Error, Registry};
use serde_json::Value;

use crate::commands;

/// A core instance. `codeless run` builds one per process and drops it
/// on exit; nothing in it outlives the process.
pub struct Session {
    registry: Registry,
}

impl Session {
    /// A session with every command registered.
    pub fn new() -> Self {
        let mut registry = Registry::new();
        commands::register_all(&mut registry);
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
