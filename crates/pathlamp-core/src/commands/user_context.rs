//! What a user command's program is given: its environment and its
//! standard input. The environment is the context variables
//! ([`pathlamp_ext::context`]) from the session's facts, every one of
//! them set or removed, so the program never sees one pathlamp's own
//! environment holds that is not about this session; the standard input
//! is the selection, the document, or closed.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pathlamp_command::Registry;
use pathlamp_ext::Stdin;
use pathlamp_ext::context::{Facts, Socket, environment};
use pathlamp_platform::spawn::Input;
use serde_json::json;

use super::fs::{canonical_root, default_root};
use super::open::Open;
use super::session::SocketSlot;

/// The environment changes and the standard input of one run.
pub(super) struct Prepared {
    /// Variables to set (`Some`) or remove (`None`).
    pub(super) env: Vec<(OsString, Option<OsString>)>,
    pub(super) stdin: Input,
}

/// A document just opened, and where the session was in it then: what a
/// program that is started for the opening, but later, is told of.
#[derive(Clone)]
pub(super) struct Opened {
    path: String,
    position: (usize, usize),
    root: PathBuf,
}

impl Opened {
    /// The open document at `path`, as the session has it now.
    pub(super) fn now(open: &Open, path: &str) -> Opened {
        let here = open.location().filter(|location| location.path == path);
        Opened {
            path: path.to_owned(),
            position: here.map_or((1, 1), |here| (here.pos.line, here.pos.col)),
            root: canonical_root(Path::new(path)),
        }
    }
}

/// What a run is given now. When it is for a document that was `opened` and
/// the session has another current one, it is of that document, with the
/// place the session had in it, and there is no selection.
pub(super) fn prepare(
    registry: &mut Registry,
    stdin: Option<Stdin>,
    opened: Option<&Opened>,
) -> Prepared {
    let socket = registry
        .state::<SocketSlot>()
        .and_then(|slot| slot.0.as_ref())
        .map(|socket| (socket.path.clone(), socket.name.clone()));
    let open = registry.state::<Open>();
    let current = open.and_then(Open::current).map(|document| &document.path);
    let left = opened.filter(|opened| current != Some(&opened.path));
    let (file, language, position, root) = match open {
        Some(open) => {
            let document = match left {
                Some(left) => open.get(&left.path),
                None => open.current(),
            };
            let file = document
                .filter(|document| open.has_file(document))
                .map(|document| document.path.clone());
            let language = document.and_then(|document| document.language.clone());
            let here = open.location();
            let here = here.map(|location| (location.pos.line, location.pos.col));
            let position = left.map(|left| left.position).or(here);
            let root = left.map_or_else(|| default_root(open), |left| left.root.clone());
            let root = root.to_string_lossy().into_owned();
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
        stdin: input(registry, stdin, left),
    }
}

/// The standard input `stdin` asks for. The selection is the client's:
/// `sel.get` says there is none (1002) or that there is no client
/// (1006), and either is an empty input, as is a missing document. In a
/// document that was `left` there is none.
fn input(registry: &mut Registry, stdin: Option<Stdin>, left: Option<&Opened>) -> Input {
    let (method, params) = match (stdin, left) {
        (Some(Stdin::Selection), Some(_)) => return Input::Bytes(Vec::new()),
        (Some(Stdin::Document), Some(left)) => ("doc.text", json!({"path": left.path})),
        (Some(Stdin::Selection), None) => ("sel.get", json!({})),
        (Some(Stdin::Document), None) => ("doc.text", json!({})),
        (Some(Stdin::None) | None, _) => return Input::Closed,
    };
    let text = registry
        .dispatch(method, params)
        .ok()
        .and_then(|value| {
            // Of a selection by lines what is taken is the whole lines.
            let taken = value["taken"]["text"].as_str();
            taken.or(value["text"].as_str()).map(str::to_owned)
        })
        .unwrap_or_default();
    Input::Bytes(text.into_bytes())
}
