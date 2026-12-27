//! The core: a [`Session`] holding the command registry with every
//! command registered, the JSON-RPC [`wire`] framing that clients and
//! `pathlamp run --batch` speak to it, and the main loop
//! ([`runtime`]) that owns a session and a client's front end.
//!
//! This is where the pure crates meet I/O: commands read files here.

mod commands;
pub mod config_files;
mod data_outline;
pub mod discovery;
mod format;
pub mod help;
mod highlight;
mod index;
pub mod jobs;
mod links;
pub mod runtime;
mod searcher;
mod session;
mod state;
mod stream;
mod symbols;
mod watch;
pub mod wire;

pub use commands::{
    ChangeSink, Edition, EditorEnv, Handoff, Handover, KeyFeed, Opener, Ran, Register, RenameError,
    Renamer, SendEnv, SocketSlot, TreeWatch, TreeWatcherFactory, held_history_entry,
    highlight_starting_in, hold_history_entry, is_put_back, repeat_search, search_number,
    type_search, typed_fault,
};
pub use config_files::{ConfigIssue, ConfigLoad};
pub use format::{Format, Formats};
pub use pathlamp_command as command;
pub use pathlamp_fs::{Change, ChangeKind, LeftOut, Read, Stamp};
pub use pathlamp_model::Document;
pub use session::Session;
pub use watch::{FileWatcher, WatcherFactory};

/// What the viewer and `pathlamp render` say of `document` if it is shown as its
/// source, as its tables miss too many cells: `None` for any other.
pub fn table_notice(document: &Document) -> Option<&'static str> {
    let is_source = document.kind == pathlamp_model::DocumentKind::Markdown
        && pathlamp_markdown::misses_too_many_cells(document);
    is_source.then_some("shown as it is written: too many table cells are missing")
}
