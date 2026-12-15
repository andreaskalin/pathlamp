//! User commands: external programs declared in configuration
//! (`[commands.<name>]`), callable as `user.<name>`, and hooks, the
//! same declarations bound to events (`[hooks."<event>"]`).
//!
//! This is a pure crate that performs no I/O: the TOML text of a
//! configuration file comes in, declarations and the problems found in
//! them, with their lines, come out. Starting a program belongs to
//! `pathlamp-platform`, the command to `pathlamp-core`.

pub mod context;
mod declare;
mod duration;
pub mod editors;
pub mod hooks;
pub mod open_with;
pub mod output;
pub mod panes;
pub mod send;
pub mod templates;

pub use declare::{
    COMMANDS_TABLE, Declaration, Declarations, Issue, Mode, NAMESPACE, Stdin, Stdout, merge, parse,
};
pub use duration::{DurationError, parse_duration};
pub use editors::{EditorTable, choose};
