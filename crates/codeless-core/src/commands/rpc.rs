//! `rpc.*`: the protocol itself.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// `rpc.ping` takes no parameters.
#[derive(Deserialize, JsonSchema)]
struct PingParams {}

/// `rpc.ping` returns an empty object.
#[derive(Serialize, JsonSchema)]
struct PingResult {}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "rpc.ping",
            Layer::Primitive,
            Stability::Stable,
            "Does nothing and returns an empty object: proves the wire is alive.",
        ),
        |_: PingParams| Ok::<_, Error>(PingResult {}),
    )
}
