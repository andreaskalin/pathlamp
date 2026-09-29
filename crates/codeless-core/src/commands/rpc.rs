//! `rpc.*`: the protocol itself.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::discovery::Discovery;

/// `rpc.ping` takes no parameters.
#[derive(Deserialize, JsonSchema)]
struct PingParams {}

/// `rpc.discover` takes no parameters.
#[derive(Deserialize, JsonSchema)]
struct DiscoverParams {}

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
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "rpc.discover",
            Layer::Primitive,
            Stability::Unstable,
            "Describes every command as an OpenRPC document: names, layers, \
             stability, descriptions, parameter and result schemas.",
        ),
        |discovery: &mut Discovery, _: DiscoverParams| Ok::<_, Error>(discovery.clone()),
    )
}
