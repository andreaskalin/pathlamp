//! What a user command's program is given: its environment and its
//! standard input. The environment is the context variables
//! ([`codeless_ext::context`]) from the session's facts, every one of
//! them set or removed, so the program never sees one codeless's own
//! environment holds that is not about this session; the standard input
//! is the selection, the document, or closed.

use std::ffi::OsString;

use codeless_command::Context;
use codeless_ext::Stdin;
use codeless_ext::context::{Facts, Socket, environment};
use codeless_model::DocumentKind;
use codeless_platform::spawn::Input;
use serde_json::json;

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

pub(super) fn prepare(ctx: &mut Context<'_, UserCommands>, stdin: Option<Stdin>) -> Prepared {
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
        stdin: input(ctx, stdin),
    }
}

/// The standard input `stdin` asks for. The selection is the client's:
/// `sel.get` says there is none (1002) or that there is no client
/// (1006), and either is an empty input, as is a missing document.
fn input(ctx: &mut Context<'_, UserCommands>, stdin: Option<Stdin>) -> Input {
    let method = match stdin {
        Some(Stdin::Selection) => "sel.get",
        Some(Stdin::Document) => "doc.text",
        Some(Stdin::None) | None => return Input::Closed,
    };
    let text = ctx
        .dispatch(method, json!({}))
        .ok()
        .and_then(|value| value["text"].as_str().map(str::to_owned))
        .unwrap_or_default();
    Input::Bytes(text.into_bytes())
}

/// Whether a document of `kind` at `path` is a file on disk: not a
/// directory, a list, the help, nor standard input.
fn is_file(kind: DocumentKind, path: &str) -> bool {
    matches!(
        kind,
        DocumentKind::Markdown | DocumentKind::Source | DocumentKind::Text | DocumentKind::Table
    ) && path != super::doc::STDIN
}
