//! The terminal commands, `term.*`. They are registered here, in the
//! client, and not in `pathlamp-core`: `pathlamp-term` sits below core
//! in the crate table and core must not depend on it. Core's
//! `Session::with_extensions` takes them in before it builds the
//! discovery document, so they are described like every other command.
//! The view commands, `view.*`, are the terminal front-end's
//! (`pathlamp_tui::register`); every session of the binary has them,
//! so under `pathlamp run`, with no client attached, they are error
//! 1006.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use pathlamp_command::{CommandSpec, Error, Layer, NoParams, RegisterError, Registry, Stability};
use pathlamp_config::{System, config_file};
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{Register, SendEnv, Session};
use pathlamp_platform::os::{Os, current_os};
use pathlamp_platform::tty;
use pathlamp_term::mouse::{self, MouseError};
use pathlamp_term::suspend::{self, SuspendError};
use pathlamp_term::{CapsReport, Overrides, detect_on, query};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Every client-side registration function.
const EXTENSIONS: [Register; 3] = [
    register,
    crate::clip_commands::register,
    pathlamp_tui::register,
];

/// The user's overrides, set once by `main` from the command line
/// before the session exists. Registration functions are plain `fn`s,
/// so this is how they reach the flags.
static OVERRIDES: OnceLock<Overrides> = OnceLock::new();

/// Records the overrides for this process; the first call wins.
pub fn set_overrides(overrides: Overrides) {
    let _ = OVERRIDES.set(overrides);
}

/// The `--config` flag, set once by `main`.
static CONFIG_FLAG: OnceLock<PathBuf> = OnceLock::new();

/// Records the `--config` path for this process; the first call wins.
pub fn set_config_flag(path: PathBuf) {
    let _ = CONFIG_FLAG.set(path);
}

/// The `--profile` flags, set once by `main`.
static PROFILE_FLAGS: OnceLock<Vec<String>> = OnceLock::new();

/// Records the `--profile` names for this process; the first call wins.
pub fn set_profile_flags(names: Vec<String>) {
    let _ = PROFILE_FLAGS.set(names);
}

/// The `--set` flags, set once by `main`.
static SET_FLAGS: OnceLock<Vec<String>> = OnceLock::new();

/// Records the `--set NAME=VALUE` assignments for this process; the
/// first call wins.
pub fn set_set_flags(assignments: Vec<String>) {
    let _ = SET_FLAGS.set(assignments);
}

/// A session with core's commands, the terminal commands and the view
/// commands, configured from the configuration file: `--config`, else
/// `$PATHLAMP_CONFIG`, else the reader's own (see [`config_file`]), with
/// the base and profile files beside it and the `--profile` names, then
/// `$PATHLAMP` and the `--set` assignments over them, and the user's
/// state and cache directories. The send commands read the environment of
/// the process, for the pane it runs in ([`SendEnv`]). A broken file does
/// not stop the session; see [`Session::config_issues`].
pub fn session() -> Session {
    let system = match current_os() {
        Os::Windows => System::Windows,
        Os::Unix | Os::MacOs => System::Unix,
    };
    let path = config_file(system, CONFIG_FLAG.get().map(PathBuf::as_path), |name| {
        std::env::var_os(name)
    });
    let profiles = PROFILE_FLAGS.get().cloned().unwrap_or_default();
    let mut session = Session::with_config(
        &EXTENSIONS,
        load(ConfigSpec {
            file: path,
            profiles,
            environment: Some(Arc::new(|| {
                std::env::var_os("PATHLAMP").map(|v| v.to_string_lossy().into_owned())
            })),
            settings: SET_FLAGS.get().cloned().unwrap_or_default(),
        }),
    );
    session
        .state_mut::<SendEnv>()
        .expect("core registers the send commands")
        .install(Box::new(|name| std::env::var_os(name)));
    session.set_state_dir(pathlamp_platform::dirs::state_dir());
    session.set_cache_dir(pathlamp_platform::dirs::cache_dir());
    session
}

/// How long a turn of the main loop waits for a search: an ordinary one is
/// drawn in the frame of the key that began it, and a key is never held up
/// by more than about half a frame.
const SEARCH_WAIT: Duration = Duration::from_millis(8);

/// [`session`] for a main loop: the viewer's and that of `serve`.
pub fn loop_session() -> Session {
    let mut session = session();
    session.set_search_wait(Some(SEARCH_WAIT));
    session
}

/// `term.suspend` returns an empty object once pathlamp is continued.
#[derive(Serialize, JsonSchema)]
struct Continued {}

#[derive(Deserialize, JsonSchema)]
struct MouseParams {
    /// Turn mouse reporting on or off. Omitted: report it unchanged.
    enabled: Option<bool>,
    /// Flip mouse reporting. Not together with `enabled`.
    #[serde(default)]
    toggle: bool,
}

/// What `term.mouse` reports.
#[derive(Serialize, JsonSchema)]
struct MouseState {
    /// Whether the terminal reports the mouse to pathlamp now.
    enabled: bool,
}

fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "term.caps",
            Layer::Primitive,
            Stability::Unstable,
            "Returns what the terminal can do, worked out from user overrides, \
             the environment and the terminal's replies to queries; for every \
             field where its value came from: override, env, query or default; \
             and what the terminal answered (`query`, with its `state`: none \
             without a terminal, skipped with --no-query, pending, answered or \
             timed_out).",
        ),
        |_: NoParams| Ok::<CapsReport, Error>(caps()),
    )?;
    registry.register(
        CommandSpec::new(
            "term.suspend",
            Layer::Primitive,
            Stability::Unstable,
            "Suspends pathlamp to the shell, like Ctrl-Z: gives the terminal \
             back, stops, and returns once continued (`fg`); the terminal is \
             then taken back and redrawn. Refused with 1004 \
             (term.no_job_control) when no job-control shell would continue \
             pathlamp, such as when it is the command of a multiplexer pane, \
             and with 1006 (term.no_terminal) when no terminal is entered.",
        ),
        |_: NoParams| {
            suspend::suspend()
                .map(|()| Continued {})
                .map_err(suspend_error)
        },
    )?;
    registry.register(
        CommandSpec::new(
            "term.mouse",
            Layer::Primitive,
            Stability::Unstable,
            "Reports whether the terminal reports the mouse to pathlamp \
             (`enabled`), and with `enabled` turns that on or off: clicks, \
             drags and the wheel (modes 1000, 1002 and 1006), never every \
             movement. `toggle=true` flips it instead, and is invalid \
             together with `enabled`. Turning it on is refused with 1004 \
             (term.mouse_never) when the session does not use the mouse \
             (`--mouse=never`, the option `term.mouse`, or a terminal \
             without mouse reporting); changing it with no terminal \
             entered is 1006 (term.no_terminal).",
        ),
        |params: MouseParams| match (params.enabled, params.toggle) {
            (Some(_), true) => Err(Error::invalid_params(
                "term.mouse_toggle_and_enabled",
                "`toggle` and `enabled` cannot be given together",
            )),
            (None, false) => Ok(MouseState {
                enabled: mouse::enabled(),
            }),
            (Some(enabled), false) => set_mouse(enabled),
            (None, true) => set_mouse(!mouse::enabled()),
        },
    )
}

fn set_mouse(on: bool) -> Result<MouseState, Error> {
    mouse::set(on)
        .map(|enabled| MouseState { enabled })
        .map_err(mouse_error)
}

fn mouse_error(error: MouseError) -> Error {
    let message = error.to_string();
    match error {
        MouseError::Never => Error::unavailable("term.mouse_never", message),
        MouseError::NotEntered => Error::no_client("term.no_terminal", message),
        MouseError::Io(_) => Error::unavailable("term.io", message),
    }
}

fn suspend_error(error: SuspendError) -> Error {
    let message = error.to_string();
    match error {
        SuspendError::NoJobControl(_) => Error::unavailable("term.no_job_control", message),
        SuspendError::NotEntered => Error::no_client("term.no_terminal", message),
        SuspendError::Io(_) => Error::unavailable("term.io", message),
    }
}

/// What the terminal can do: `term.caps`. The viewer's capabilities,
/// upgraded by the terminal's replies, once it has set them up
/// (`pathlamp_term::query`); otherwise [`detected`].
pub fn caps() -> CapsReport {
    query::report().unwrap_or_else(detected)
}

/// What the terminal can do according to the overrides, the environment
/// and, on Windows, the console alone.
pub fn detected() -> CapsReport {
    let overrides = OVERRIDES.get().cloned().unwrap_or_default();
    detect_on(
        &|name| std::env::var(name).ok(),
        &overrides,
        tty::vt_console(),
    )
}

#[cfg(test)]
mod tests {
    use pathlamp_core::discovery;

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
        for name in [
            "term.caps",
            "term.mouse",
            "term.suspend",
            "clip.copy",
            "clip.policy",
        ] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
    }
}
