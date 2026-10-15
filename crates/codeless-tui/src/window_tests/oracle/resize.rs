//! `view.resize`: the attached client's size, set by command.
//!
//! A terminal client learns its size from the terminal; the virtual
//! client of headless mode has no terminal, so a script tells it. The
//! size is attached the way a terminal resize attaches it
//! ([`ViewState::attach`]: the document is laid out again when the width
//! changed) and the next present is a full redraw.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::window_tests::oracle::view::{Size, ViewState};

#[derive(Deserialize, JsonSchema)]
struct ResizeParams {
    /// Columns, at least 1.
    width: u16,
    /// Rows, at least 1.
    height: u16,
}

#[derive(Serialize, JsonSchema)]
struct Empty {}

/// Registers `view.resize`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "view.resize",
            Layer::View,
            Stability::Unstable,
            "Sets the attached client's size to `width` columns by `height` \
             rows, as a terminal resize would: the document is laid out \
             again at the new width and the screen is redrawn in full. \
             For the virtual client of `codeless serve --headless`. Error \
             1005 (invalid params) for a size of zero; error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |view: &mut ViewState, p: ResizeParams| {
            view.client_size()?;
            if p.width == 0 || p.height == 0 {
                return Err(Error::invalid_params(
                    "view.bad_size",
                    "the size must be at least 1x1",
                ));
            }
            view.attach(Size {
                width: p.width,
                height: p.height,
            });
            view.resized = true;
            Ok::<_, Error>(Empty {})
        },
    )
}
