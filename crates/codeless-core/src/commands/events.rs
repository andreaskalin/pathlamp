//! `events.*`: subscribing a connection to the event bus.
//!
//! These two commands are connection-level (`docs/decisions.md`, P7):
//! `codeless-rpc` intercepts them on the connection thread, because only
//! it knows the connection. They are registered here so that
//! `rpc.discover` lists them with their schemas. A call that reaches the
//! dispatcher came from somewhere without a socket (`codeless run`, a
//! key binding), so it is `1004`.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// `events.subscribe` takes the event-name patterns to receive.
#[derive(Deserialize, JsonSchema)]
struct SubscribeParams {
    /// Exact names or globs: `nav.*`, `doc.reloaded`, `*`.
    #[allow(dead_code)]
    patterns: Vec<String>,
}

/// `events.unsubscribe` takes the patterns to drop; none drops all.
#[derive(Deserialize, JsonSchema)]
struct UnsubscribeParams {
    /// The patterns given to `events.subscribe`; omit to end the stream.
    #[allow(dead_code)]
    patterns: Option<Vec<String>>,
}

/// Both commands return an empty object.
#[derive(Serialize, JsonSchema)]
struct Empty {}

fn no_connection(command: &str) -> Error {
    Error::unavailable(
        "events.no_connection",
        format!("{command} needs a socket connection to stream events on"),
    )
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "events.subscribe",
            Layer::Primitive,
            Stability::Unstable,
            "Turns the calling socket connection into an event stream: after \
             the reply it receives an `event` notification for every \
             published event whose name matches one of `patterns`. Only on a \
             socket connection; elsewhere 1004.",
        ),
        |_: SubscribeParams| Err::<Empty, _>(no_connection("events.subscribe")),
    )?;
    registry.register(
        CommandSpec::new(
            "events.unsubscribe",
            Layer::Primitive,
            Stability::Unstable,
            "Ends or narrows the calling connection's event stream: without \
             `patterns`, all of it; with them, those subscriptions. Only on a \
             socket connection; elsewhere 1004.",
        ),
        |_: UnsubscribeParams| Err::<Empty, _>(no_connection("events.unsubscribe")),
    )
}
