//! What a user command's program is given: its environment and its
//! standard input. The environment is the context variables
//! ([`codeless_ext::context`]) from the session's facts, every one of
//! them set or removed, so the program never sees one codeless's own
//! environment holds that is not about this session; stdin is closed.

use std::ffi::OsString;

use codeless_command::Context;
use codeless_ext::context::{Facts, Socket, environment};
use codeless_model::DocumentKind;
use codeless_platform::spawn::Input;

use super::fs::default_root;
use super::open::Open;
use super::session::SocketSlot;
use super::user::UserCommands;

/// The environment changes and the standard input of one run.
pub(super) struct Prepared {
    /// Variables to set (`Some`) or remove (`None`).
    pub(super) env: Vec<(OsString, Option<OsString>)>,
    pub(super) stdin: Input,
}

pub(super) fn prepare(ctx: &mut Context<'_, UserCommands>) -> Prepared {
    let socket = ctx
        .other_state::<SocketSlot>()
        .and_then(|slot| slot.0.as_ref())
        .map(|socket| (socket.path.clone(), socket.name.clone()));
    let open = ctx.other_state::<Open>();
    let (file, language, position, root) = match open {
        Some(open) => {
            let document = open.current();
            let file = document
                .filter(|document| is_file(document.kind, &document.path))
                .map(|document| document.path.clone());
            let language = document.and_then(|document| document.language.clone());
            let position = open
                .location()
                .map(|location| (location.pos.line, location.pos.col));
            let root = default_root(open).to_string_lossy().into_owned();
            (file, language, position, Some(root))
        }
        None => (None, None, None, None),
    };
    let facts = Facts {
        socket: socket.as_ref().map(|(path, name)| Socket { path, name }),
        file: file.as_deref(),
        position,
        language: language.as_deref(),
        root: root.as_deref(),
    };
    Prepared {
        env: environment(&facts)
            .into_iter()
            .map(|(name, value)| (OsString::from(name), value.map(OsString::from)))
            .collect(),
        stdin: Input::Closed,
    }
}

/// Whether a document of `kind` at `path` is a file on disk: not a
/// directory, a list, the help, nor standard input.
fn is_file(kind: DocumentKind, path: &str) -> bool {
    matches!(
        kind,
        DocumentKind::Markdown | DocumentKind::Source | DocumentKind::Text | DocumentKind::Table
    ) && path != super::doc::STDIN
}
