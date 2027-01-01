//! Every command, one module per namespace. [`NAMESPACES`] is the one
//! list of them.

use pathlamp_command::{RegisterError, Registry};

use crate::discovery::{self, Discovery};
use crate::state::StateDir;

mod bookmark;
mod changes;
mod config;
mod dir;
mod doc;
pub use doc::check_untyped;
pub(crate) use doc::{diff_file_path, file_refusal, leased_refusal};
mod editor;
mod events;
mod follow;
mod fs;
mod git;
mod git_blame;
mod git_diff;
mod git_marks;
mod git_patience;
mod git_show;
mod git_status;
mod help;
mod hooks;
mod job;
mod keys;
mod mark;
mod nav;
mod open;
mod open_with;
mod preview;
mod prompt;
mod providers;
mod rpc;
mod search;
mod search_files;
mod search_headings;
mod search_history;
mod search_tree;
mod send;
mod session;
mod sym;
mod text;
mod user;
mod user_context;
mod user_output;
mod visited;

/// Whether follow mode is on, and whether it is paused.
pub(crate) fn follow_state(registry: &Registry) -> (bool, bool) {
    follow::state(registry)
}

pub use changes::{ChangeSink, TreeWatch, TreeWatcherFactory};
pub(crate) use changes::{note_unread, set_factory as set_tree_watcher_factory};
pub(crate) use config::apply_rules;

/// The change feed's drain, and follow mode's act on what it published.
/// True when the feed published.
pub(crate) fn drain_changes(registry: &mut Registry) -> bool {
    let published = changes::drain(registry);
    follow::act(registry, &published);
    !published.is_empty()
}
pub(crate) use doc::{
    Compared, Reloaded, carry_out_asks, exchange, may_have_outline, note_reads, other_view, parse,
    parse_text, publish_entered, reload_parsed,
};
pub use editor::EditorEnv;
pub use fs::named_file;
pub(crate) use fs::{fallback_root, hold_list, home_dir};
pub use git::GitLimits;
pub(crate) use git::set_limits as set_git_limits;
pub(crate) use git_marks::{hold as hold_git_marks, marked_kind, sync as sync_marks};
pub(crate) use hooks::{
    act, apply as apply_hooks, asked_for_too, caused_by, causes, is_no_reload, rest,
    run as run_hooks,
};
pub use keys::{KeyFeed, Ran};
pub(crate) use keys::{
    apply_user_file as apply_user_keys, awaits_prompt, contexts_mut, contexts_mut_keeping_typed,
    drop_awaiting, feed_key, key_timeout, pending, run_awaiting,
};
pub(crate) use nav::{heading_trail, jump_list, see_with};
pub use open::Edition;
pub(crate) use open::{Open, Patience, with_patience};
pub use open::{SearchTrail, held_history_entry, hold_history_entry, is_put_back, search_number};
pub use open_with::Opener;
pub(crate) use open_with::apply as apply_open_with;
pub(crate) use preview::Previews;
pub(crate) use providers::Providers;
pub use search::{
    FoundLines, filter_now, find_lines, highlight_starting_in, highlight_starting_in_any,
    repeat_search, show_lines, type_search, typed_fault,
};
pub(crate) use search_tree::{grow, hold as hold_tree_search};
pub use send::{PairedSend, PaneJob, PaneRow, PaneSend, SendEnv, listed_panes, send_to_paired};
pub(crate) use session::{Closed, SocketInfo};
pub use session::{RenameError, Renamer, SocketSlot};
pub use sym::FilledList;
pub(crate) use sym::{fill_list, project_in_list};
pub(crate) use user::apply as apply_user_commands;
pub use user::{Handoff, Handover};
pub(crate) use visited::record as record_visits;

/// A registration function: adds a group of commands to a registry.
pub type Register = fn(&mut Registry) -> Result<(), RegisterError>;

/// Each namespace's registration function.
const NAMESPACES: &[Register] = &[
    rpc::register,
    doc::register,
    bookmark::register,
    config::register,
    dir::register,
    events::register,
    fs::register,
    git::register,
    help::register,
    hooks::register,
    job::register,
    keys::register,
    mark::register,
    nav::register,
    visited::register,
    preview::register,
    prompt::register,
    search::register,
    search_files::register,
    search_headings::register,
    search_history::register,
    search_tree::register,
    session::register,
    sym::register,
    text::register,
    user::register,
];

/// Registers every command, then fills the [`Discovery`] slot that
/// `rpc.discover` serves from the finished registry. This is the one
/// place that does it: the refresh comes after the whole list, so the
/// document includes every command, `rpc.discover` itself among them.
/// A registration error is a bug in this crate (a bad or duplicate
/// name), so it panics. `extensions` are a client's own commands,
/// registered after core's so that they are in the document too.
pub(crate) fn register_all(registry: &mut Registry, extensions: &[Register]) {
    registry
        .insert_state(Discovery::default())
        .expect("the discovery slot is inserted once");
    registry
        .insert_state(StateDir::default())
        .expect("the state directory slot is inserted once");
    for register in NAMESPACES.iter().chain(extensions) {
        register(registry).expect("command registration is valid");
    }
    refresh_discovery(registry);
}

/// Builds the [`Discovery`] document again from the registry, for
/// `rpc.discover`: after [`register_all`], and whenever the command set
/// changes (the user commands, at start-up and on `config.reload`).
pub(crate) fn refresh_discovery(registry: &mut Registry) {
    let document = discovery::build(registry);
    *registry
        .state_mut::<Discovery>()
        .expect("the discovery slot is inserted at registration") = document;
}
