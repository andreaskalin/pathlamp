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

/// Why [`run_command`] did not start the command.
#[derive(Debug)]
pub enum CommandError {
    /// The command line has no program in it.
    Empty,
    /// The program could not be started.
    Spawn {
        program: String,
        source: std::io::Error,
    },
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CommandError::Empty => f.write_str("the clipboard command is empty"),
            CommandError::Spawn { program, source } => {
                write!(f, "cannot run the clipboard command `{program}`: {source}")
            }
        }
    }
}

impl std::error::Error for CommandError {}

/// Starts the clipboard command line `command` with `text` on its
/// standard input, and returns without waiting for it.
///
/// Clipboard programs such as `xclip` and `wl-copy` stay alive to own
/// the selection, so the program is not awaited and its exit status is
/// not known. There is no shell: the line is split on whitespace into
/// the program and its arguments, with no quoting, and the text never
/// goes anywhere but the standard input. Standard output and error go
/// nowhere, so a program that forks cannot hold a pipe of ours.
///
/// Two detached threads see to the rest: one writes the text and closes
/// the input (a broken pipe is not an error), one waits for the program
/// so that it is reaped. `leak_guard` only keeps them from living for
/// ever: a program still running after it is killed. Only a failure to
/// start is an error.
pub fn run_command(
    command: &str,
    text: &str,
    leak_guard: std::time::Duration,
) -> Result<(), CommandError> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let mut words = command.split_whitespace();
    let program = words.next().ok_or(CommandError::Empty)?;
    let mut child = Command::new(program)
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| CommandError::Spawn {
            program: program.to_owned(),
            source,
        })?;
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let bytes = text.as_bytes().to_vec();
    std::thread::spawn(move || {
        let _ = stdin.write_all(&bytes);
    });
    std::thread::spawn(move || {
        let deadline = Instant::now() + leak_guard;
        loop {
            match child.try_wait() {
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                Ok(Some(_)) | Err(_) => return,
            }
        }
    });
    Ok(())
}

/// A native clipboard program and the fixed arguments that make it write
/// the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backend {
    pub program: &'static str,
    pub args: &'static [&'static str],
}

/// The programs to look for, best first.
pub fn candidates(_signals: &Signals) -> Vec<Backend> {
    todo!()
}

/// The first of [`candidates`] for which `on_path` says yes.
pub fn choose_backend(_signals: &Signals, _on_path: &dyn Fn(&str) -> bool) -> Option<Backend> {
    todo!()
}

/// The executable file `program` names in the directories of `path`
/// (a `PATH` value), without running anything.
pub fn find_on_path(_program: &str, _path: &std::ffi::OsStr) -> Option<std::path::PathBuf> {
    todo!()
}

/// Why [`copy_native`] did not start a backend.
#[derive(Debug)]
pub enum NativeError {
    /// None of the programs looked for is on `PATH`.
    Missing { looked_for: Vec<&'static str> },
    /// The program found could not be started.
    Spawn(CommandError),
}

/// Starts the program at `program` with `args` and `text` on stdin, and
/// returns without waiting. `leak_guard` of `None` never kills it.
pub fn spawn(
    _program: &std::path::Path,
    _args: &[&str],
    _text: &str,
    _leak_guard: Option<std::time::Duration>,
) -> Result<(), CommandError> {
    todo!()
}

/// Copies `text` with the native backend for `signals` found in `path`.
pub fn copy_native(
    _signals: &Signals,
    _path: &std::ffi::OsStr,
    _text: &str,
) -> Result<Backend, NativeError> {
    todo!()
}
