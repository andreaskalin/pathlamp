//! Clipboard: which mechanism `auto` picks, and running a clipboard
//! command.

/// The operating system family, as far as the clipboard cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux and the other Unixes, where a graphical session sets
    /// `DISPLAY` or `WAYLAND_DISPLAY`.
    Unix,
    /// macOS: `pbcopy` works with no `DISPLAY`.
    MacOs,
    /// Windows: `clip.exe` works with no `DISPLAY`.
    Windows,
}

/// What the environment says about where codeless runs. Values are the
/// raw variables; empty counts as unset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signals {
    pub os: Os,
    pub ssh_connection: Option<String>,
    pub ssh_tty: Option<String>,
    pub display: Option<String>,
    pub wayland_display: Option<String>,
}

/// The mechanism `auto` resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    Osc52,
    Native,
}

/// The signals for `os`, read with `get` (an environment lookup).
/// Empty values are unset.
pub fn signals_with(os: Os, get: &dyn Fn(&str) -> Option<String>) -> Signals {
    let read = |name: &str| get(name).filter(|value| !value.is_empty());
    Signals {
        os,
        ssh_connection: read("SSH_CONNECTION"),
        ssh_tty: read("SSH_TTY"),
        display: read("DISPLAY"),
        wayland_display: read("WAYLAND_DISPLAY"),
    }
}

/// The operating system this build runs on.
pub fn current_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::MacOs
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Unix
    }
}

/// The signals of the real environment on the real operating system.
pub fn signals_from_env() -> Signals {
    signals_with(current_os(), &|name| std::env::var(name).ok())
}

/// The mechanism `auto` uses for `signals`.
///
/// A session is remote when ssh says so (`SSH_CONNECTION` or `SSH_TTY`),
/// and, on a Unix that is not macOS, when there is no graphical display
/// (`DISPLAY`, `WAYLAND_DISPLAY`): that also catches Eternal Terminal,
/// which is not known to set the ssh variables. macOS and Windows have a
/// clipboard without a `DISPLAY`, so its absence there says nothing.
/// Remote sessions use OSC 52, local ones the native clipboard.
pub fn resolve(signals: &Signals) -> Mechanism {
    let set = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty());
    let ssh = set(&signals.ssh_connection) || set(&signals.ssh_tty);
    let no_display = !set(&signals.display) && !set(&signals.wayland_display);
    if ssh || (signals.os == Os::Unix && no_display) {
        Mechanism::Osc52
    } else {
        Mechanism::Native
    }
}

/// Why [`run_command`] did not copy.
#[derive(Debug)]
pub enum CommandError {
    /// The command line has no program in it.
    Empty,
    /// The program could not be started.
    Spawn {
        program: String,
        source: std::io::Error,
    },
    /// The program ran and did not succeed. `status` is its exit status,
    /// `None` when a signal ended it.
    Failed {
        program: String,
        status: Option<i32>,
        stderr: String,
    },
    /// The program was still running at the deadline and was killed.
    TimedOut {
        program: String,
        after: std::time::Duration,
    },
}

/// Runs the clipboard command line `command` with `text` on its standard
/// input. See the story for the rules; stub.
pub fn run_command(
    _command: &str,
    _text: &str,
    _timeout: std::time::Duration,
) -> Result<(), CommandError> {
    Err(CommandError::Empty)
}
