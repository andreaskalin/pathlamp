//! Platform abstraction: signals, terminal control, clipboard, local IPC, and runtime directories.
//!
//! This crate contains all platform-specific code that differs between operating systems.

pub mod clipboard;
pub mod console;
pub mod dirs;
pub mod editor;
pub mod fs;
pub mod hidden;
pub mod host;
pub mod ipc;
pub mod links;
pub mod os;
pub mod paths;
pub mod private;
pub mod regular;
pub mod sight;
pub mod signals;
pub mod spawn;
pub mod tty;
mod which;
