//! The core: a [`Session`] holding the command registry with every
//! command registered, and the JSON-RPC [`wire`] framing that clients
//! and `codeless run --batch` speak to it.
//!
//! This is where the pure crates meet I/O: commands read files here.

mod commands;
pub mod discovery;
mod placeholder_keymap;
mod session;
pub mod wire;

pub use codeless_command as command;
pub use commands::{KeyFeed, Ran, Register};
pub use session::Session;
