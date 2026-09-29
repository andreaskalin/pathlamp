//! The terminal commands, `term.*`. They are registered here, in the
//! client, and not in `codeless-core`: `codeless-term` sits below core
//! in the crate table and core must not depend on it. Core's
//! `Session::with_extensions` takes them in before it builds the
//! discovery document, so they are described like every other command.
//! The view commands, `view.*`, are the terminal front-end's
//! (`codeless_tui::register`); every session of the binary has them,
//! so under `codeless run`, with no client attached, they are error
//! 1006.

use std::sync::OnceLock;

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_core::{Register, Session};
use codeless_term::suspend::{self, SuspendError};
use codeless_term::{CapsReport, Overrides, detect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Every client-side registration function.
const EXTENSIONS: [Register; 2] = [register, codeless_tui::register];

/// The user's overrides, set once by `main` from the command line
/// before the session exists. Registration functions are plain `fn`s,
/// so this is how they reach the flags.
static OVERRIDES: OnceLock<Overrides> = OnceLock::new();

/// Records the overrides for this process; the first call wins.
pub fn set_overrides(overrides: Overrides) {
    let _ = OVERRIDES.set(overrides);
}

/// A session with core's commands, the terminal commands and the view
/// commands.
pub fn session() -> Session {
    Session::with_extensions(&EXTENSIONS)
}

/// `term.caps` and `term.suspend` take no parameters.
#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// `term.suspend` returns an empty object once codeless is continued.
#[derive(Serialize, JsonSchema)]
struct Continued {}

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
        |_: NoParams| Ok::<CapsReport, Error>(caps()),
    )?;
    registry.register(
        CommandSpec::new(
            "term.suspend",
            Layer::Primitive,
            Stability::Unstable,
            "Suspends codeless to the shell, like Ctrl-Z: gives the terminal \
             back, stops, and returns once continued (`fg`); the terminal is \
             then taken back and redrawn. Refused with 1004 \
             (term.no_job_control) when no job-control shell would continue \
             codeless, such as when it is the command of a multiplexer pane, \
             and with 1006 (term.no_terminal) when no terminal is entered.",
        ),
        |_: NoParams| {
            suspend::suspend()
                .map(|()| Continued {})
                .map_err(suspend_error)
        },
    )
}

fn suspend_error(error: SuspendError) -> Error {
    let message = error.to_string();
    match error {
        SuspendError::NoJobControl(_) => Error::unavailable("term.no_job_control", message),
        SuspendError::NotEntered => Error::no_client("term.no_terminal", message),
        SuspendError::Io(_) => Error::unavailable("term.io", message),
    }
}

/// What the terminal can do, from the overrides and the environment:
/// `term.caps`.
pub fn caps() -> CapsReport {
    let overrides = OVERRIDES.get().cloned().unwrap_or_default();
    detect(&|name| std::env::var(name).ok(), &overrides)
}

#[cfg(test)]
mod tests {
    use codeless_core::discovery;

    use super::*;

    #[test]
    fn every_term_command_is_registered_and_completely_described() {
        let session = session();
        let document = discovery::build(session.registry());
        assert_eq!(discovery::check_complete(&document), Ok(()));
        let names = serde_json::to_value(&document).unwrap()["methods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|method| method["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        for name in ["term.caps", "term.suspend"] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
    }
}
