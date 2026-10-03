//! `session.*`: the session itself. `session.close` marks the session
//! closed; whoever runs it (the terminal UI's event loop, later a
//! headless server) ends it after the command in hand. `session.info`
//! reports the open documents and the current location.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_model::Location;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc::DocInfo;
use super::open::Open;

/// Whether `session.close` has run.
#[derive(Default)]
pub(crate) struct Closed(pub(crate) bool);

#[derive(Deserialize, JsonSchema)]
pub(super) struct NoParams {}

/// `session.close` returns an empty object.
#[derive(Serialize, JsonSchema)]
struct Empty {}

#[derive(Serialize, JsonSchema)]
struct InfoResult {
    /// `--session NAME`, else the process id.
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

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Closed::default())?;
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
    registry.register_with_state(
        CommandSpec::new(
            "session.info",
            Layer::Session,
            Stability::Unstable,
            "Reports the session: its name, the open documents, the current \
             document and the current location with its generation.",
        ),
        |open: &mut Open, _: NoParams| {
            Ok::<_, Error>(InfoResult {
                name: std::process::id().to_string(),
                documents: open.documents().iter().map(DocInfo::of).collect(),
                current: open.current().map(|d| d.path.clone()),
                location: open.location().cloned(),
                generation: open.generation(),
            })
        },
    )
}
