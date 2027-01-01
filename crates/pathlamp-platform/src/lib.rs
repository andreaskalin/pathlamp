//! Platform abstraction: signals, terminal control, clipboard, local IPC, and runtime directories.
//!
//! This crate contains all platform-specific code that differs between operating systems.

pub mod beneath;
pub mod clipboard;
pub mod console;
pub mod dirs;
pub mod editor;
pub mod fs;
pub mod hidden;
pub mod host;
#[cfg(all(test, unix))]
#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
pub mod ipc;
pub mod links;
mod listed;
pub mod os;
pub mod paths;
pub mod private;
pub mod progress;
pub mod regular;
pub mod sight;
pub mod signals;
pub mod spawn;
pub mod tty;
mod which;
