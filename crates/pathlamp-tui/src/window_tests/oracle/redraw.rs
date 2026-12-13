//! `view.redraw`: a full redraw of the current frame, on demand.
//!
//! A command cannot reach the client that draws, so it leaves a request
//! in a slot of the session's registry, and the client takes it after
//! each dispatch of the main loop (see [`front_end`](crate::window_tests::oracle::front_end)). The request is a full redraw at the
//! size the client reads from its terminal at that moment: the same
//! path every resize takes.

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Whether `view.redraw` ran since the loop last looked.
#[derive(Default)]
pub(crate) struct Requested(bool);

impl Requested {
    /// Whether a redraw was requested; clears the request.
    pub(crate) fn take(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

#[derive(Serialize, JsonSchema)]
struct Empty {}

/// Registers `view.redraw`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Requested::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "view.redraw",
            Layer::View,
            Stability::Unstable,
            "Redraws the attached client's screen in full: reads the \
             terminal's current size, lays the document out again if the \
             width changed, clears the screen and repaints every line. It \
             never updates only part of the screen. Error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, Requested>, _: NoParams| {
            // `view.info` is 1006 without a client.
            context.dispatch("view.info", json!({}))?;
            context.state_mut().0 = true;
            Ok::<_, Error>(Empty {})
        },
    )
}
