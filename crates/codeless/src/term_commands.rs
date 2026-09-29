//! The terminal commands, `term.*`. They are registered here, in the
//! client, and not in `codeless-core`: `codeless-term` sits below core
//! in the crate table and core must not depend on it. Core's
//! `Session::with_extensions` takes them in before it builds the
//! discovery document, so they are described like every other command.
//! The same holds for later client-side namespaces such as `view.*`.

use std::sync::OnceLock;

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_core::{Register, Session};
use codeless_term::{CapsReport, Overrides, detect};
use schemars::JsonSchema;
use serde::Deserialize;

/// Every client-side registration function.
const EXTENSIONS: [Register; 1] = [register];

/// The user's overrides, set once by `main` from the command line
/// before the session exists. Registration functions are plain `fn`s,
/// so this is how they reach the flags.
static OVERRIDES: OnceLock<Overrides> = OnceLock::new();

/// Records the overrides for this process; the first call wins.
pub fn set_overrides(overrides: Overrides) {
    let _ = OVERRIDES.set(overrides);
}

/// A session with core's commands and the terminal commands.
pub fn session() -> Session {
    Session::with_extensions(&EXTENSIONS)
}

/// `term.caps` takes no parameters.
#[derive(Deserialize, JsonSchema)]
struct CapsParams {}

fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "term.caps",
            Layer::Primitive,
            Stability::Unstable,
            "Returns what the terminal can do, worked out from user overrides \
             and the environment, and for every field where its value came \
             from: override, env or default.",
        ),
        |_: CapsParams| Ok::<CapsReport, Error>(caps()),
    )
}

fn caps() -> CapsReport {
    let overrides = OVERRIDES.get().cloned().unwrap_or_default();
    detect(&|name| std::env::var(name).ok(), &overrides)
}
