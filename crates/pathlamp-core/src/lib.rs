//! The core: a [`Session`] holding the command registry with every
//! command registered, the JSON-RPC [`wire`] framing that clients and
//! `pathlamp run --batch` speak to it, and the main loop
//! ([`runtime`]) that owns a session and a client's front end.
//!
//! This is where the pure crates meet I/O: commands read files here.

mod aside;
mod commands;
pub mod config_files;
mod data_outline;
pub mod discovery;
mod draw;
mod format;
pub mod help;
mod highlight;
#[cfg(test)]
#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
mod index;
pub mod jobs;
mod links;
mod reading;
pub mod runtime;
mod searcher;
mod session;
mod state;
mod stream;
mod symbols;
#[cfg(test)]
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;
mod watch;
pub mod wire;
mod written;

#[doc(hidden)]
pub use aside::drop_aside;
pub use commands::named_file;
pub use commands::{
    ChangeSink, Edition, EditorEnv, FilledList, FoundLines, GitLimits, Handoff, Handover, KeyFeed,
    Opener, PairedSend, PaneJob, PaneRow, PaneSend, Ran, Register, RenameError, Renamer,
    SearchTrail, SendEnv, SocketSlot, TreeWatch, TreeWatcherFactory, check_untyped, filter_now,
    find_lines, held_history_entry, highlight_starting_in, highlight_starting_in_any,
    hold_history_entry, is_put_back, listed_panes, repeat_search, search_number, send_to_paired,
    show_lines, type_search, typed_fault,
};
pub use config_files::{ConfigIssue, ConfigLoad};
pub use draw::{Drawable, ImageStep, drawable, drawables, is_within_a_line};
pub use format::{Format, Formats, Looked};
pub use pathlamp_command as command;
pub use pathlamp_draw::{Bitmap, CellPixels, Ink, PictureLook};
pub use pathlamp_fs::{Change, ChangeKind, LeftOut, Read, Stamp};
#[doc(hidden)]
pub use pathlamp_markdown::Heading;
pub use pathlamp_model::Document;
#[doc(hidden)]
pub use reading::{OtherView, Reading, job as reading_job, reading, was_exchanged, was_unasked};
pub use session::Session;
pub use stream::{leads_to_pipe, names_stdin, place_of};
pub use watch::{FileWatcher, WatcherFactory};
pub use written::{Piece as WrittenPiece, as_written, pieces as written_pieces, relink};
