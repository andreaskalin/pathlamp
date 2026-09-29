//! `session.*`: the session's own lifetime. `session.close` marks the
//! session closed; whoever runs it (the terminal UI's event loop, later
//! a headless server) ends it after the command in hand.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Whether `session.close` has run.
#[derive(Default)]
pub(crate) struct Closed(pub(crate) bool);

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// `session.close` returns an empty object.
#[derive(Serialize, JsonSchema)]
struct Empty {}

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
    )
}
