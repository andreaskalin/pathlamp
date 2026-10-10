//! `clip.copy`: copying text to the user's clipboard. Registered here,
//! in the client, for the same reason as the `term.*` commands: the
//! mechanism is `codeless-term`'s, and core must not depend on it. With
//! no terminal entered (a headless session, `codeless run`) it still
//! answers; see [`codeless_term::clipboard`].

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_term::clipboard::{self, ClipError, Copied};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    /// The text to copy.
    text: String,
    /// Cut text above the cap to fit instead of refusing it.
    #[serde(default)]
    truncate: bool,
}

/// What `clip.copy` reports.
#[derive(Serialize, JsonSchema)]
struct Sent {
    /// Bytes of text sent.
    bytes: usize,
    /// Whether the text was cut to fit.
    truncated: bool,
}

pub fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Copies `text` to the clipboard of the terminal's user with one \
             OSC 52 sequence (`ESC ] 52 ; c ; <base64> ESC \\`), and returns \
             the number of bytes of text sent (`bytes`). One copy takes at \
             most 74 994 bytes: above that it is refused with 1003 \
             (clip.too_large) and nothing is sent, unless `truncate` is true, \
             which cuts the text at a character boundary (`truncated` says \
             whether it did). With no terminal entered, as in a headless \
             session, nothing reaches a terminal.",
        ),
        |params: CopyParams| {
            clipboard::copy(&params.text, params.truncate)
                .map(|Copied { bytes, truncated }| Sent { bytes, truncated })
                .map_err(clip_error)
        },
    )
}

fn clip_error(error: ClipError) -> Error {
    let message = error.to_string();
    match error {
        ClipError::TooLarge { len, max } => Error::not_permitted("clip.too_large", message)
            .with_data("len", len.into())
            .with_data("max", max.into()),
        ClipError::NotEntered => Error::no_client("term.no_terminal", message),
        ClipError::Io(_) => Error::unavailable("term.io", message),
    }
}
