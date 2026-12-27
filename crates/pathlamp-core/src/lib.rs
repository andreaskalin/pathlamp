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
pub use pathlamp_fs::{Change, ChangeKind, Read, Stamp};
pub use pathlamp_model::Document;
pub use session::Session;
pub use watch::{FileWatcher, WatcherFactory};

/// What the viewer and `pathlamp render` say of `document`, if a table of it
/// is shown as text: `None` for one that is shown as its reader expects.
pub fn table_notice(document: &Document) -> Option<&'static str> {
    let has_one = document.kind == pathlamp_model::DocumentKind::Markdown
        && pathlamp_markdown::has_table_as_text(document);
    has_one.then_some("a table is shown as it is written: too many of its cells are missing")
}
