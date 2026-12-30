//! `session.*`: the session itself. `session.close` marks the session
//! closed; whoever runs it (the terminal UI's event loop, later a
//! headless server) ends it after the command in hand. `session.info`
//! reports the open documents and the current location.
//! `session.rename` renames the socket through the renamer its owner
//! installed (`Session::set_renamer`), and the session's name and
//! socket follow, for `session.info` and for every program started
//! afterwards.

use std::ffi::OsString;
use std::path::PathBuf;

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_ext::context::{Facts, Socket, environment};
use pathlamp_model::Location;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc::DocInfo;
use super::fs::default_root;
use super::open::Open;

/// Whether `session.close` has run.
#[derive(Default)]
pub(crate) struct Closed(pub(crate) bool);

/// The control socket the session is served on, once its owner has
/// told it (`Session::set_socket`).
#[derive(Default)]
pub struct SocketSlot(pub(crate) Option<SocketInfo>);

impl SocketSlot {
    /// The environment for a program pathlamp starts that is not a user
    /// command: `PATHLAMP_SOCKET` and `PATHLAMP_SESSION` set to the
    /// session's own, or both removed when there is no socket, so that
    /// the program never sees those of an outer pathlamp. Pairs as
    /// [`RunSpec::env`](pathlamp_platform::spawn::RunSpec::env) takes them.
    pub fn environment(&self) -> Vec<(OsString, Option<OsString>)> {
        let facts = Facts {
            socket: self.0.as_ref().map(|socket| Socket {
                path: &socket.path,
                name: &socket.name,
            }),
            ..Facts::default()
        };
        environment(&facts)
            .into_iter()
            .filter(|(name, _)| matches!(*name, "PATHLAMP_SOCKET" | "PATHLAMP_SESSION"))
            .map(|(name, value)| (OsString::from(name), value.map(OsString::from)))
            .collect()
    }
}

pub(crate) struct SocketInfo {
    pub(crate) path: String,
    pub(crate) name: String,
    /// What renames the socket file, when its owner gave one.
    pub(crate) renamer: Option<Renamer>,
}

/// Why the socket could not be renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameError {
    /// The name is not a plain file name, or makes a path too long for
    /// a socket; the message says which.
    InvalidName(String),
    /// A running session has the name.
    Taken(String),
    /// Renaming the file failed.
    Failed(String),
}

/// Renames the session's socket file to the socket of the session
/// name given; returns its new path. Installed by the socket's owner
/// (`Session::set_renamer`).
pub type Renamer = Box<dyn Fn(&str) -> Result<PathBuf, RenameError> + Send>;

/// `session.list` lists the sessions running for this user.
#[derive(Serialize, JsonSchema)]
struct ListResult {
    /// The running sessions, by name.
    sessions: Vec<ListedSession>,
}

#[derive(Serialize, JsonSchema)]
struct ListedSession {
    /// The session's name.
    name: String,
    /// The path of its socket.
    socket: String,
    /// The project root it shows, as its `session.info` gives it; absent
    /// when it did not answer within half a second.
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<String>,
    /// The path of its current document, or null; absent with `root`.
    #[serde(skip_serializing_if = "Option::is_none")]
    current: Option<Option<String>>,
}

#[derive(Serialize, JsonSchema)]
struct InfoResult {
    /// The session's name: `--session NAME`, else a name made from the
    /// project folder (`NAME`, `NAME-2`, …), else the process id; as
    /// `session.rename` last set it.
    name: String,
    /// The open documents, the most recently opened last.
    documents: Vec<DocInfo>,
    /// The path of the current document, or null.
    current: Option<String>,
    /// The project root of the current document, else of the working
    /// directory, as `fs.root` finds it.
    root: String,
    /// The current location, or null when no document is open.
    location: Option<Location>,
    /// Raised each time a command moves the current location; a client
    /// that sees it change shows the current document at the location.
    generation: u64,
}

/// `session.rename` takes the new name.
#[derive(Deserialize, JsonSchema)]
struct RenameParams {
    /// The new session name: a plain file name.
    name: String,
}

/// `session.rename` gives the session's name and socket afterwards.
#[derive(Serialize, JsonSchema)]
struct RenameResult {
    /// The session's name.
    name: String,
    /// The path of its socket.
    socket: String,
}

/// `session.rename name=NAME` on the session's socket.
fn rename(slot: &mut SocketSlot, name: String) -> Result<RenameResult, Error> {
    let Some(socket) = slot.0.as_mut() else {
        return Err(Error::unavailable(
            "session.no_socket",
            "this session has no socket to rename (--no-socket, or pathlamp run)",
        ));
    };
    if name != socket.name {
        let Some(renamer) = &socket.renamer else {
            return Err(Error::unavailable(
                "session.no_socket",
                "this session's socket cannot be renamed",
            ));
        };
        let path = renamer(&name).map_err(|error| match error {
            RenameError::InvalidName(message) => Error::not_found("session.invalid_name", message),
            RenameError::Taken(message) => Error::not_permitted("session.name_taken", message),
            RenameError::Failed(message) => Error::internal("session.rename_failed", message),
        })?;
        socket.path = path.to_string_lossy().into_owned();
        socket.name = name;
    }
    Ok(RenameResult {
        name: socket.name.clone(),
        socket: socket.path.clone(),
    })
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Closed::default())?;
    registry.insert_state(SocketSlot::default())?;
    registry.register_with_state(
        CommandSpec::new(
            "session.close",
            Layer::Session,
            Stability::Unstable,
            "Closes the session. Its owner ends it once the current batch of \
             commands has run: the terminal UI quits, restoring the terminal. \
             The `q` key is bound to it in the base layer.",
        ),
        |closed: &mut Closed, _: NoParams| {
            closed.0 = true;
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "session.info",
            Layer::Session,
            Stability::Unstable,
            "Reports the session: its name, the open documents, the current \
             document and the current location with its generation, and \
             `root`, the project root of the current document, else of the \
             working directory.",
        ),
        |ctx: &mut Context<'_, Open>, _: NoParams| {
            let name = ctx
                .other_state::<SocketSlot>()
                .and_then(|slot| slot.0.as_ref().map(|socket| socket.name.clone()))
                .unwrap_or_else(|| std::process::id().to_string());
            let documents = DocInfo::of_all(ctx.registry_mut());
            let open = ctx.state_mut();
            Ok::<_, Error>(InfoResult {
                name,
                documents,
                current: open.current().map(|d| d.path.clone()),
                root: default_root(open).to_string_lossy().into_owned(),
                location: open.location().cloned(),
                generation: open.generation(),
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "session.rename",
            Layer::Session,
            Stability::Unstable,
            "Renames the session to `name`: its socket file is renamed, so \
             that `pathlamp ctl --session NAME` finds it at once, connected \
             clients stay connected, and programs started afterwards get the \
             new `PATHLAMP_SESSION` and `PATHLAMP_SOCKET` (a program started \
             before keeps the old path). Returns `name` and `socket`. The \
             session's own name changes nothing. A name that is not a plain \
             file name is 1001 (session.invalid_name), the name of another \
             running session 1003 (session.name_taken), a session without a \
             socket 1004 (session.no_socket).",
        ),
        |slot: &mut SocketSlot, p: RenameParams| rename(slot, p.name),
    )?;
    registry.register(
        CommandSpec::new(
            "session.list",
            Layer::Session,
            Stability::Unstable,
            "Lists the running sessions: the sockets in the runtime directory \
             that accept a connection, each with `name` and `socket`, and \
             `root` and `current` as its `session.info` gives them; every \
             session is asked at once and given half a second, and one that \
             does not answer in time is listed with `name` and `socket` only. \
             Answered by the client (`pathlamp ctl`), which enumerates the \
             directory; without a socket, 1004.",
        ),
        |_: NoParams| {
            Err::<ListResult, _>(Error::unavailable(
                "session.no_socket",
                "session.list needs a socket client to enumerate the sessions",
            ))
        },
    )
}
