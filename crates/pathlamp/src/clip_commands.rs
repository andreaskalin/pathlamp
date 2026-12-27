//! `clip.copy` and `clip.policy`: copying text to the user's clipboard.
//! Registered here, in the client, for the same reason as the `term.*`
//! commands: the OSC 52 mechanism is `pathlamp-term`'s, and core must
//! not depend on it.
//!
//! The policy is the option `clipboard`, read from the session's
//! configuration at each call; `clip.policy` sets that option. It names
//! a mechanism, or `auto`, which
//! [`pathlamp_platform::clipboard::resolve`] settles from the
//! environment. A copy uses one mechanism, except `osc52+native`
//! (named, or what `auto` settles on inside a multiplexer), which sends
//! the one text both ways.

use std::ffi::OsString;
use std::sync::OnceLock;
use std::time::Duration;

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_config::clipboard::Policy;
use pathlamp_core::SocketSlot;
use pathlamp_core::config_files::ConfigLoad;
use pathlamp_platform::clipboard::{
    self as platform, CommandError, Mechanism, NativeError, Signals,
};
use pathlamp_term::clipboard::{self, ClipError, Copied};
use pathlamp_term::{CapsReport, Source, lifecycle};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::term_commands;

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    /// The text to copy.
    text: String,
    /// Cut text above the cap to fit instead of refusing it.
    #[serde(default)]
    truncate: bool,
}

/// What `clip.copy` reports.
#[derive(Debug, Serialize, JsonSchema)]
struct Sent {
    /// Bytes of text sent.
    bytes: usize,
    /// Whether the text was cut to fit.
    truncated: bool,
    /// With `osc52+native`: the leg that failed while the other went.
    #[serde(skip_serializing_if = "Option::is_none")]
    failed: Option<Failed>,
}

/// A leg of a double copy that did not go while the other did.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
struct Failed {
    /// The leg: `osc52` or `native`.
    mechanism: &'static str,
    /// The error kind the leg would have been as a mechanism of its own.
    kind: String,
    /// That error's message.
    message: String,
}

/// What `clip.policy` reports.
#[derive(Serialize, JsonSchema)]
struct PolicyState {
    /// The policy as configured: `auto`, `osc52`, `native`,
    /// `osc52+native`, `command:<cmd>` or `off`.
    policy: String,
    /// The mechanism a copy uses now: `osc52`, `native`,
    /// `osc52+native`, `command` or `off`. For `auto` it is what the environment decided.
    mechanism: &'static str,
}

#[derive(Deserialize, JsonSchema)]
struct PolicyParams {
    /// Set the policy for this session: `auto`, `osc52`, `native`,
    /// `osc52+native`, `command:<cmd>` or `off`. Omitted: report it unchanged.
    policy: Option<String>,
}

/// How long the threads that feed and reap a clipboard command live at
/// most; a program still running then is killed. A leak guard only: a
/// copy never waits for the command.
const LEAK_GUARD: Duration = Duration::from_secs(10);

/// The environment `auto` reads, taken at first use: it does not change
/// while the process runs.
fn signals() -> &'static Signals {
    static SIGNALS: OnceLock<Signals> = OnceLock::new();
    SIGNALS.get_or_init(platform::signals_from_env)
}

/// The session's policy: the option `clipboard`, `auto` if it is
/// somehow unreadable.
fn policy(config: &ConfigLoad) -> Policy {
    config
        .options
        .get("clipboard")
        .ok()
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or(Policy::Auto)
}

/// The one mechanism a copy uses.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Resolved {
    Osc52,
    Native,
    Osc52Native,
    Command(String),
    Off,
}

impl Resolved {
    fn name(&self) -> &'static str {
        match self {
            Resolved::Osc52 => "osc52",
            Resolved::Native => "native",
            Resolved::Osc52Native => "osc52+native",
            Resolved::Command(_) => "command",
            Resolved::Off => "off",
        }
    }
}

/// The mechanism `policy` stands for in the environment `signals` gives.
fn resolve(policy: &Policy, signals: &Signals) -> Resolved {
    match policy {
        Policy::Auto => match platform::resolve(signals) {
            Mechanism::Osc52 => Resolved::Osc52,
            Mechanism::Native => Resolved::Native,
            Mechanism::Osc52Native => Resolved::Osc52Native,
        },
        Policy::Osc52 => Resolved::Osc52,
        Policy::Native => Resolved::Native,
        Policy::Osc52Native => Resolved::Osc52Native,
        Policy::Command(command) => Resolved::Command(command.clone()),
        Policy::Off => Resolved::Off,
    }
}

pub fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Copies `text` to the user's clipboard with the \
             mechanism the policy (`clip.policy`, the option \
             `clipboard`) stands for, and returns the number of bytes of \
             text sent (`bytes`). One copy takes at most 74 994 bytes: above \
             that it is refused with 1003 (clip.too_large) and nothing is \
             sent, unless `truncate` is true, which cuts the text at a \
             character boundary (`truncated` says whether it did). \
             `osc52` writes one OSC 52 sequence \
             (`ESC ] 52 ; c ; <base64> ESC \\`) to the terminal, and with no \
             terminal entered, as in a headless session or under `pathlamp \
             run`, is refused with 1006 (term.no_terminal); on a terminal \
             known to have no OSC 52 (`term.caps` reports `osc52` false \
             from `env` or `query`: TERM linux, ansi, vt100 and the like, \
             dumb, or a VTE terminal such as GNOME Terminal) it is refused \
             with 1004 (clip.osc52_unsupported) and nothing is written. \
             `native` is \
             refused with 1004 (clip.native_unavailable) until a native \
             backend is built in. `command:<cmd>` runs the command with the \
             text on its standard input and returns once it is started, not \
             when it is done, so its success is not known; a program that \
             cannot be started is 1004 (clip.command_missing, or \
             clip.command_spawn). \
             `osc52+native` sends the one text both ways, OSC 52 first and \
             then the native program, and succeeds when either leg does; \
             `failed` (`mechanism`, `kind`, `message`) names a leg that did \
             not go while the other did, and when both fail the error is the \
             OSC 52 leg's with the native leg's in `data.native`. \
             `off` is refused with 1004 (clip.off).",
        ),
        |context: &mut Context<'_, ConfigLoad>, params: CopyParams| {
            let env = context
                .other_state::<SocketSlot>()
                .map(|slot| slot.environment())
                .unwrap_or_default();
            copy(
                &policy(context.state_mut()),
                &params.text,
                params.truncate,
                &env,
            )
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "clip.policy",
            Layer::Session,
            Stability::Unstable,
            "Reports the clipboard policy of the session (`policy`) and the \
             mechanism it resolves to now (`mechanism`: osc52, native, \
             osc52+native, command or off); with `policy` (`auto`, `osc52`, \
             `native`, `osc52+native`, `command:<cmd>` or `off`) it sets the \
             policy for the running session first. `auto` inside a \
             multiplexer (ZELLIJ, TMUX or STY set) is osc52+native with a \
             display or on macOS and Windows, and osc52 with none on a Unix; \
             outside one it is osc52 in a remote session (SSH_CONNECTION or \
             SSH_TTY set, or on a Unix that is not macOS with neither DISPLAY \
             nor WAYLAND_DISPLAY) and native otherwise. A policy that is not \
             one of those is -32602 (clip.bad_policy).",
        ),
        |config: &mut ConfigLoad, params: PolicyParams| {
            if let Some(text) = params.policy {
                let valid: Policy = text
                    .parse()
                    .map_err(|message: String| Error::invalid_params("clip.bad_policy", message))?;
                config.options.set("clipboard", json!(valid.to_string()))?;
            }
            let policy = policy(config);
            let mechanism = resolve(&policy, signals()).name();
            Ok::<_, Error>(PolicyState {
                policy: policy.to_string(),
                mechanism,
            })
        },
    )
}

/// One copy, by the mechanism the policy gives.
fn copy(
    policy: &Policy,
    text: &str,
    truncate: bool,
    env: &[(OsString, Option<OsString>)],
) -> Result<Sent, Error> {
    let mechanism = resolve(policy, signals());
    let sent = match &mechanism {
        Resolved::Off => {
            return Err(Error::unavailable(
                "clip.off",
                "copying is off: the clipboard policy is `off`",
            ));
        }
        Resolved::Osc52 => {
            return osc52(text, truncate).map(|Copied { bytes, truncated }| Sent {
                bytes,
                truncated,
                failed: None,
            });
        }
        _ => clipboard::fit(text, truncate).map_err(clip_error)?,
    };
    match mechanism {
        Resolved::Native => {
            let path = std::env::var_os("PATH").unwrap_or_default();
            platform::copy_native(signals(), &path, sent, env)
                .map(|_| Sent {
                    bytes: sent.len(),
                    truncated: sent.len() < text.len(),
                    failed: None,
                })
                .map_err(native_error)
        }
        Resolved::Command(command) => platform::run_command(&command, sent, LEAK_GUARD, env)
            .map(|()| Sent {
                bytes: sent.len(),
                truncated: sent.len() < text.len(),
                failed: None,
            })
            .map_err(command_error),
        Resolved::Osc52Native => {
            let osc52 = osc52(sent, false).map(|_| ());
            let path = std::env::var_os("PATH").unwrap_or_default();
            let native = platform::copy_native(signals(), &path, sent, env)
                .map(|_| ())
                .map_err(native_error);
            both_ways(
                osc52,
                native,
                Sent {
                    bytes: sent.len(),
                    truncated: sent.len() < text.len(),
                    failed: None,
                },
            )
        }
        Resolved::Osc52 | Resolved::Off => unreachable!("handled above"),
    }
}

/// The OSC 52 leg: refused with 1003 above the cap, 1006 with no
/// terminal, and 1004 `clip.osc52_unsupported` on a terminal known to
/// lack OSC 52 (`term.caps` reports `osc52: false` from `env` or
/// `query`: the console class, `dumb` and VTE). A `false` that is only
/// the default (an xterm, tmux) still sends: OSC 52 may work there with
/// configuration.
fn osc52(text: &str, truncate: bool) -> Result<Copied, Error> {
    clipboard::fit(text, truncate).map_err(clip_error)?;
    if lifecycle::entered() {
        let report = term_commands::caps();
        let known = matches!(report.sources.osc52, Source::Env | Source::Query);
        if !report.caps.osc52 && known {
            return Err(Error::unavailable(
                "clip.osc52_unsupported",
                no_osc52(&report, signals()),
            ));
        }
    }
    clipboard::copy(text, truncate).map_err(clip_error)
}

/// Why a terminal known to lack OSC 52 gets no copy, and a way out.
/// VTE's words fit what an 80-column status line has beside a long path.
fn no_osc52(report: &CapsReport, signals: &Signals) -> &'static str {
    if !report.vte_drops_osc52() {
        "this terminal does not take OSC 52 (TERM says so); use the policy \
         `native` or `command:<cmd>`"
    } else if platform::native_reaches_reader(signals) {
        "the terminal drops copies: set clipboard=native"
    } else {
        "the terminal drops copies: use Shift and the mouse"
    }
}

/// The outcome of a copy that went both ways, from what each leg gave:
/// a success when either leg went, with `failed` naming the other; when
/// both failed, the OSC 52 leg's error with the native leg's in `data`.
fn both_ways(
    osc52: Result<(), Error>,
    native: Result<(), Error>,
    sent: Sent,
) -> Result<Sent, Error> {
    let failed = |mechanism, error: &Error| Failed {
        mechanism,
        kind: error.kind().to_owned(),
        message: error.message().to_owned(),
    };
    match (osc52, native) {
        (Ok(()), Ok(())) => Ok(sent),
        (Ok(()), Err(error)) => Ok(Sent {
            failed: Some(failed("native", &error)),
            ..sent
        }),
        (Err(error), Ok(())) => Ok(Sent {
            failed: Some(failed("osc52", &error)),
            ..sent
        }),
        (Err(error), Err(native)) => Err(error.with_data(
            "native",
            json!({ "kind": native.kind(), "message": native.message() }),
        )),
    }
}

fn native_error(error: NativeError) -> Error {
    match error {
        NativeError::Missing { looked_for } => Error::unavailable(
            "clip.native_missing",
            format!(
                "no native clipboard program found on PATH (looked for {}); a copy uses \
                 one mechanism and does not fall back to osc52, so install one of them \
                 or use the policy `osc52` or `command:<cmd>`",
                looked_for.join(", ")
            ),
        ),
        NativeError::Spawn(error) => Error::unavailable("clip.native_spawn", error.to_string()),
    }
}

fn command_error(error: CommandError) -> Error {
    let message = error.to_string();
    match error {
        CommandError::Empty => Error::invalid_params("clip.bad_policy", message),
        CommandError::Spawn { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            Error::unavailable("clip.command_missing", message)
        }
        CommandError::Spawn { .. } => Error::unavailable("clip.command_spawn", message),
    }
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

#[cfg(test)]
mod tests {
    use pathlamp_platform::clipboard::Os;

    use super::*;

    fn signals(ssh: bool) -> Signals {
        Signals {
            os: Os::Unix,
            ssh_connection: ssh.then(|| "a 1 b 22".to_owned()),
            ssh_tty: None,
            display: (!ssh).then(|| ":0".to_owned()),
            wayland_display: None,
            zellij: None,
            tmux: None,
            sty: None,
        }
    }

    /// The way out that a VTE terminal is told of on `os` with `vars` set.
    fn advice(os: Os, vars: &[&str]) -> &'static str {
        let vte = |name: &str| match name {
            "TERM" => Some("xterm-256color".to_owned()),
            "VTE_VERSION" => Some("8403".to_owned()),
            _ => None,
        };
        let report = pathlamp_term::detect(&vte, &pathlamp_term::Overrides::default());
        let set = |name: &str| vars.contains(&name).then(|| "x".to_owned());
        no_osc52(&report, &platform::signals_with(os, &set))
    }

    const NATIVE: &str = "the terminal drops copies: set clipboard=native";
    const SHIFT: &str = "the terminal drops copies: use Shift and the mouse";

    #[test]
    fn guard_the_advice_is_native_where_that_clipboard_is_the_readers() {
        for os in [Os::MacOs, Os::Windows] {
            assert_eq!(advice(os, &[]), NATIVE, "{os:?}");
        }
        assert_eq!(advice(Os::Unix, &["DISPLAY"]), NATIVE);
        assert_eq!(advice(Os::Unix, &["SSH_TTY", "DISPLAY"]), NATIVE);
        assert_eq!(advice(Os::Unix, &[]), SHIFT);
        assert_eq!(advice(Os::Unix, &["SSH_TTY"]), SHIFT);
    }

    #[test]
    fn over_ssh_the_clipboard_of_a_mac_or_windows_is_not_advised() {
        for os in [Os::MacOs, Os::Windows] {
            assert_eq!(advice(os, &["SSH_CONNECTION"]), SHIFT, "{os:?}");
        }
    }

    #[test]
    fn a_named_mechanism_ignores_the_environment() {
        for ssh in [true, false] {
            let s = signals(ssh);
            assert_eq!(resolve(&Policy::Osc52, &s), Resolved::Osc52);
            assert_eq!(resolve(&Policy::Native, &s), Resolved::Native);
            assert_eq!(resolve(&Policy::Off, &s), Resolved::Off);
            assert_eq!(
                resolve(&Policy::Command("x -y".to_owned()), &s),
                Resolved::Command("x -y".to_owned())
            );
        }
    }

    #[test]
    fn auto_follows_the_environment() {
        assert_eq!(resolve(&Policy::Auto, &signals(true)), Resolved::Osc52);
        assert_eq!(resolve(&Policy::Auto, &signals(false)), Resolved::Native);
    }

    fn mux(display: bool) -> Signals {
        Signals {
            zellij: Some("0".to_owned()),
            display: display.then(|| ":0".to_owned()),
            ..signals(false)
        }
    }

    #[test]
    fn auto_in_a_multiplexer_includes_osc52() {
        assert_eq!(resolve(&Policy::Auto, &mux(true)), Resolved::Osc52Native);
        assert_eq!(resolve(&Policy::Auto, &mux(false)), Resolved::Osc52);
    }

    #[test]
    fn the_named_policy_is_both_ways_in_every_environment() {
        let remote = signals(true);
        for s in [signals(false), remote, mux(true), mux(false)] {
            assert_eq!(resolve(&Policy::Osc52Native, &s), Resolved::Osc52Native);
        }
    }

    #[test]
    fn explicit_policies_resolve_to_their_own_mechanism_in_any_environment() {
        let some = |on: bool| on.then(|| "x".to_owned());
        for bits in 0..128u8 {
            let s = Signals {
                os: Os::Unix,
                ssh_connection: some(bits & 1 != 0),
                ssh_tty: some(bits & 2 != 0),
                display: some(bits & 4 != 0),
                wayland_display: some(bits & 8 != 0),
                zellij: some(bits & 16 != 0),
                tmux: some(bits & 32 != 0),
                sty: some(bits & 64 != 0),
            };
            assert_eq!(resolve(&Policy::Osc52, &s), Resolved::Osc52, "{bits:07b}");
            assert_eq!(resolve(&Policy::Native, &s), Resolved::Native, "{bits:07b}");
            assert_eq!(resolve(&Policy::Off, &s), Resolved::Off, "{bits:07b}");
            assert_eq!(
                resolve(&Policy::Osc52Native, &s),
                Resolved::Osc52Native,
                "{bits:07b}"
            );
        }
    }

    fn sent() -> Sent {
        Sent {
            bytes: 5,
            truncated: false,
            failed: None,
        }
    }

    fn no_terminal() -> Error {
        Error::no_client("term.no_terminal", "no terminal is entered")
    }

    fn native_missing() -> Error {
        Error::unavailable("clip.native_missing", "no native clipboard program")
    }

    #[test]
    fn both_legs_going_is_a_plain_success() {
        let result = both_ways(Ok(()), Ok(()), sent()).unwrap();
        assert_eq!(result.failed, None);
        assert_eq!(result.bytes, 5);
    }

    #[test]
    fn the_native_leg_failing_while_osc52_went_is_reported_not_an_error() {
        let result = both_ways(Ok(()), Err(native_missing()), sent()).unwrap();
        assert_eq!(
            result.failed,
            Some(Failed {
                mechanism: "native",
                kind: "clip.native_missing".to_owned(),
                message: "no native clipboard program".to_owned(),
            })
        );
    }

    #[test]
    fn the_osc52_leg_failing_while_native_went_is_reported_not_an_error() {
        let result = both_ways(Err(no_terminal()), Ok(()), sent()).unwrap();
        let failed = result.failed.unwrap();
        assert_eq!(failed.mechanism, "osc52");
        assert_eq!(failed.kind, "term.no_terminal");
    }

    #[test]
    fn both_legs_failing_is_the_osc52_error_with_the_native_one_in_data() {
        let error = both_ways(Err(no_terminal()), Err(native_missing()), sent()).unwrap_err();
        assert_eq!(error.code(), no_terminal().code());
        assert_eq!(error.kind(), "term.no_terminal");
        assert_eq!(
            error.data("native"),
            Some(&json!({
                "kind": "clip.native_missing",
                "message": "no native clipboard program"
            }))
        );
    }

    #[test]
    fn mechanisms_are_named_for_the_report() {
        assert_eq!(Resolved::Osc52Native.name(), "osc52+native");
        assert_eq!(Resolved::Osc52.name(), "osc52");
        assert_eq!(Resolved::Native.name(), "native");
        assert_eq!(Resolved::Command(String::new()).name(), "command");
        assert_eq!(Resolved::Off.name(), "off");
    }

    #[test]
    fn two_sessions_in_one_process_keep_their_own_policy() {
        let mut first = crate::term_commands::session();
        let mut second = crate::term_commands::session();
        first
            .dispatch("clip.policy", json!({ "policy": "off" }))
            .unwrap();
        second
            .dispatch("clip.policy", json!({ "policy": "osc52" }))
            .unwrap();
        assert_eq!(
            first.dispatch("clip.policy", json!({})).unwrap()["policy"],
            "off"
        );
        assert_eq!(
            second.dispatch("clip.policy", json!({})).unwrap()["policy"],
            "osc52"
        );
        assert_eq!(
            first.dispatch("config.get", json!({ "name": "clipboard" })),
            Ok(json!("off"))
        );
    }
}
