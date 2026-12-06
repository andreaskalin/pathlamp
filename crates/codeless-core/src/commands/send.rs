//! `user.send_zellij` and `user.send_tmux`: a text sent as a bracketed
//! paste to the pane `[send.<tool>]` names, through the tool's own
//! remote-control program.
//!
//! Stub of the red step (ext 3, send-adapters): registered, refusing
//! every call.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// The text to send.
    #[allow(dead_code)]
    text: String,
}

fn register_tool(registry: &mut Registry, name: &'static str) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            name,
            Layer::Session,
            Stability::Unstable,
            "Sends `text` to a terminal pane. Not built yet.",
        ),
        move |_: Params| -> Result<Value, Error> {
            Err(Error::internal(
                "send.unimplemented",
                format!("{name} is not built yet"),
            ))
        },
    )
}

/// Registers `user.send_zellij`.
pub(super) fn register_zellij(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(registry, "user.send_zellij")
}

/// Registers `user.send_tmux`.
pub(super) fn register_tmux(registry: &mut Registry) -> Result<(), RegisterError> {
    register_tool(registry, "user.send_tmux")
}
