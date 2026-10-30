//! Clipboard: which mechanism `auto` picks, and running a clipboard
//! command.

use std::ffi::OsString;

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
    pub zellij: Option<String>,
    pub tmux: Option<String>,
    pub sty: Option<String>,
}

/// The mechanism `auto` resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    Osc52,
    Native,
    /// Both at once, for one text.
    Osc52Native,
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
        zellij: read("ZELLIJ"),
        tmux: read("TMUX"),
        sty: read("STY"),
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

/// The mechanism `auto` uses for `signals`, in two steps.
///
/// Outside a multiplexer: a session is remote when ssh says so
/// (`SSH_CONNECTION` or `SSH_TTY`), and, on a Unix that is not macOS,
/// when there is no graphical display (`DISPLAY`, `WAYLAND_DISPLAY`):
/// that also catches Eternal Terminal, which is not known to set the ssh
/// variables. macOS and Windows have a clipboard without a `DISPLAY`, so
/// its absence there says nothing. Remote sessions use OSC 52, local ones
/// the native clipboard.
///
/// Inside a multiplexer (`ZELLIJ`, `TMUX`, screen's `STY`) the
/// environment is the session's start, not where the reader sits, so it
/// is no evidence: the copy goes by OSC 52, and by the native program as
/// well where one would be used locally, that is with a display or on
/// macOS and Windows.
pub fn resolve(signals: &Signals) -> Mechanism {
    let set = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty());
    let multiplexer = set(&signals.zellij) || set(&signals.tmux) || set(&signals.sty);
    let ssh = set(&signals.ssh_connection) || set(&signals.ssh_tty);
    let no_display = !set(&signals.display) && !set(&signals.wayland_display);
    let native_possible = signals.os != Os::Unix || !no_display;
    if multiplexer {
        if native_possible {
            Mechanism::Osc52Native
        } else {
            Mechanism::Osc52
        }
    } else if ssh || !native_possible {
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
/// goes anywhere but the standard input. See [`spawn`] for the rest;
/// `leak_guard` is its guard: a program still running after it is
/// killed. `env` is applied to the environment the program inherits:
/// a variable set (`Some`) or removed (`None`). Only a failure to start
/// is an error.
pub fn run_command(
    command: &str,
    text: &str,
    leak_guard: std::time::Duration,
    env: &[(OsString, Option<OsString>)],
) -> Result<(), CommandError> {
    let mut words = command.split_whitespace();
    let program = words.next().ok_or(CommandError::Empty)?;
    let args: Vec<&str> = words.collect();
    spawn(
        std::path::Path::new(program),
        &args,
        text,
        Some(leak_guard),
        env,
    )
}

/// How long [`spawn`] waits for the text to be written to the program.
const WRITE_GRACE: std::time::Duration = std::time::Duration::from_millis(50);

/// Starts `program` with `args` and `text` on its standard input, and
/// returns without waiting for it to finish. Standard output and error go nowhere, so a
/// program that forks cannot hold a pipe of ours.
///
/// Two detached threads see to the rest: one writes the text and closes
/// the input (a broken pipe is not an error), one waits for the program
/// so that it is reaped. With a `leak_guard` a program still running
/// after it is killed, so that the threads do not live for ever; with
/// `None` the program is waited for however long it lives, which is what
/// a program that owns the clipboard needs: killing it would empty the
/// clipboard. `env` is applied as in [`run_command`].
pub fn spawn(
    program: &std::path::Path,
    args: &[&str],
    text: &str,
    leak_guard: Option<std::time::Duration>,
    env: &[(OsString, Option<OsString>)],
) -> Result<(), CommandError> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::spawn::apply_env(&mut command, env);
    let mut child = command.spawn().map_err(|source| CommandError::Spawn {
        program: program.display().to_string(),
        source,
    })?;
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let bytes = text.as_bytes().to_vec();
    let (written, wrote) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = stdin.write_all(&bytes);
        let _ = written.send(());
    });
    // A process that exits right after the copy, as `codeless run` does,
    // would take the writer with it: give the write a moment, no more
    // than a frame, to land in the pipe. Text that fits the pipe does at
    // once, whatever the program does with it.
    let _ = wrote.recv_timeout(WRITE_GRACE);
    std::thread::spawn(move || {
        let Some(leak_guard) = leak_guard else {
            let _ = child.wait();
            return;
        };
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
///
/// `wl-copy` in a Wayland session; `xclip` then `xsel` where there is an
/// X display (also under XWayland, when `wl-copy` is not installed);
/// `pbcopy` on macOS; `clip.exe` on Windows and, last, on a Unix, where
/// it exists only under WSL. The arguments are those that make each tool
/// write the clipboard selection and not the primary one: `xclip
/// -selection clipboard` (its man page: the selection is `primary`,
/// `secondary` or `clipboard`) and `xsel --clipboard --input` (its man
/// page: `-b`/`--clipboard` operates on the clipboard selection, `-i`
/// reads stdin); `wl-copy`, `pbcopy` and `clip.exe` have only the one.
pub fn candidates(signals: &Signals) -> Vec<Backend> {
    const WL_COPY: Backend = Backend {
        program: "wl-copy",
        args: &[],
    };
    const XCLIP: Backend = Backend {
        program: "xclip",
        args: &["-selection", "clipboard"],
    };
    const XSEL: Backend = Backend {
        program: "xsel",
        args: &["--clipboard", "--input"],
    };
    const PBCOPY: Backend = Backend {
        program: "pbcopy",
        args: &[],
    };
    const CLIP_EXE: Backend = Backend {
        program: "clip.exe",
        args: &[],
    };
    let set = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty());
    match signals.os {
        Os::MacOs => vec![PBCOPY],
        Os::Windows => vec![CLIP_EXE],
        Os::Unix => {
            let mut list = Vec::new();
            if set(&signals.wayland_display) {
                list.push(WL_COPY);
            }
            if set(&signals.display) {
                list.extend([XCLIP, XSEL]);
            }
            list.push(CLIP_EXE);
            list
        }
    }
}

/// The first of [`candidates`] for which `on_path` says yes.
pub fn choose_backend(signals: &Signals, on_path: &dyn Fn(&str) -> bool) -> Option<Backend> {
    candidates(signals)
        .into_iter()
        .find(|backend| on_path(backend.program))
}

/// The executable file `program` names in the directories of `path`
/// (a `PATH` value), without running anything.
///
/// A relative or empty entry is skipped, so that nothing is ever run
/// from the current directory by accident; so is a `program` that is
/// itself a path.
pub fn find_on_path(program: &str, path: &std::ffi::OsStr) -> Option<std::path::PathBuf> {
    if program.is_empty() || program.contains(['/', '\\']) {
        return None;
    }
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable_file(candidate))
}

#[cfg(unix)]
fn is_executable_file(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable_file(path: &std::path::Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

/// Why [`copy_native`] did not start a backend.
#[derive(Debug)]
pub enum NativeError {
    /// None of the programs looked for is on `PATH`.
    Missing { looked_for: Vec<&'static str> },
    /// The program found could not be started.
    Spawn(CommandError),
}

/// Starts the best native backend for `signals` found in `path` (a
/// `PATH` value) with `text` on its standard input, and returns which
/// one without waiting for it. It is never killed: it may own the
/// clipboard. `env` is applied as in [`run_command`].
pub fn copy_native(
    signals: &Signals,
    path: &std::ffi::OsStr,
    text: &str,
    env: &[(OsString, Option<OsString>)],
) -> Result<Backend, NativeError> {
    let candidates = candidates(signals);
    for backend in &candidates {
        if let Some(found) = find_on_path(backend.program, path) {
            spawn(&found, backend.args, text, None, env).map_err(NativeError::Spawn)?;
            return Ok(*backend);
        }
    }
    Err(NativeError::Missing {
        looked_for: candidates.iter().map(|b| b.program).collect(),
    })
}
