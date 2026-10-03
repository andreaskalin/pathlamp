//! The core: a [`Session`] holding the command registry with every
//! command registered, the JSON-RPC [`wire`] framing that clients and
//! `codeless run --batch` speak to it, and the main loop
//! ([`runtime`]) that owns a session and a client's front end.
//!
//! This is where the pure crates meet I/O: commands read files here.

mod commands;
pub mod discovery;
pub mod jobs;
mod placeholder_keymap;
pub mod runtime;
mod session;
pub mod wire;

pub use codeless_command as command;
pub use commands::{KeyFeed, Ran, Register};
pub use session::Session;
