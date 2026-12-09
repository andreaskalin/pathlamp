//! `session.*`: the session itself. `session.close` marks the session
//! closed; whoever runs it (the terminal UI's event loop, later a
//! headless server) ends it after the command in hand. `session.info`
//! reports the open documents and the current location.

use std::ffi::OsString;
use std::path::PathBuf;

use codeless_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use codeless_ext::context::{Facts, Socket, environment};
use codeless_model::Location;
use schemars::JsonSchema;
use serde::Serialize;

use super::doc::DocInfo;
use super::open::Open;

/// Whether `session.close` has run.
#[derive(Default)]
pub(crate) struct Closed(pub(crate) bool);

/// The control socket the session is served on, once its owner has
/// told it (`Session::set_socket`).
#[derive(Default)]
pub struct SocketSlot(pub(crate) Option<SocketInfo>);

impl SocketSlot {
    /// The environment for a program codeless starts that is not a user
    /// command: `CODELESS_SOCKET` and `CODELESS_SESSION` set to the
    /// session's own, or both removed when there is no socket, so that
    /// the program never sees those of an outer codeless. Pairs as
    /// [`RunSpec::env`](codeless_platform::spawn::RunSpec::env) takes them.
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
            .filter(|(name, _)| matches!(*name, "CODELESS_SOCKET" | "CODELESS_SESSION"))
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
}

#[derive(Serialize, JsonSchema)]
struct InfoResult {
    /// The session's name: `--session NAME`, else the process id.
    name: String,
    /// The open documents, the most recently opened last.
    documents: Vec<DocInfo>,
    /// The path of the current document, or null.
    current: Option<String>,
    /// The current location, or null when no document is open.
    location: Option<Location>,
    /// Raised each time a command moves the current location; a client
    /// that sees it change shows the current document at the location.
    generation: u64,
}

/// `session.rename` takes the new name.
#[derive(serde::Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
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
             document and the current location with its generation.",
        ),
        |ctx: &mut Context<'_, Open>, _: NoParams| {
            let name = ctx
                .other_state::<SocketSlot>()
                .and_then(|slot| slot.0.as_ref().map(|socket| socket.name.clone()))
                .unwrap_or_else(|| std::process::id().to_string());
            let open = ctx.state_mut();
            Ok::<_, Error>(InfoResult {
                name,
                documents: open.documents().iter().map(DocInfo::of).collect(),
                current: open.current().map(|d| d.path.clone()),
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
            "Renames the session.",
        ),
        |_: &mut SocketSlot, _: RenameParams| {
            Err::<RenameResult, _>(Error::unavailable("session.no_socket", "not yet"))
        },
    )?;
    registry.register(
        CommandSpec::new(
            "session.list",
            Layer::Session,
            Stability::Unstable,
            "Lists the running sessions: the sockets in the runtime directory \
             that accept a connection. Answered by the client (`codeless ctl`), \
             which enumerates the directory; without a socket, 1004.",
        ),
        |_: NoParams| {
            Err::<ListResult, _>(Error::unavailable(
                "session.no_socket",
                "session.list needs a socket client to enumerate the sessions",
            ))
        },
    )
}
