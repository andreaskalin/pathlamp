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

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CommandError::Empty => f.write_str("the clipboard command is empty"),
            CommandError::Spawn { program, source } => {
                write!(f, "cannot run the clipboard command `{program}`: {source}")
            }
            CommandError::Failed {
                program,
                status,
                stderr,
            } => {
                match status {
                    Some(status) => write!(
                        f,
                        "the clipboard command `{program}` exited with status {status}"
                    )?,
                    None => write!(f, "the clipboard command `{program}` was ended by a signal")?,
                }
                let stderr = stderr.trim();
                if stderr.is_empty() {
                    Ok(())
                } else {
                    write!(f, ": {stderr}")
                }
            }
            CommandError::TimedOut { program, after } => write!(
                f,
                "the clipboard command `{program}` did not finish in {} ms and was stopped",
                after.as_millis()
            ),
        }
    }
}

impl std::error::Error for CommandError {}

/// The most of a command's standard error kept for the error message.
const STDERR_KEPT: u64 = 512;

/// Runs the clipboard command line `command` with `text` on its standard
/// input, and waits at most `timeout` for it to exit successfully.
///
/// There is no shell: the line is split on whitespace into the program
/// and its arguments, with no quoting, and the text never goes anywhere
/// but the standard input. The text is written from a thread so that a
/// program that does not read it cannot block the caller; a broken pipe
/// is not an error. Standard output is discarded and the start of
/// standard error goes into [`CommandError::Failed`]. A program still
/// running at the deadline is killed.
pub fn run_command(
    command: &str,
    text: &str,
    timeout: std::time::Duration,
) -> Result<(), CommandError> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let mut words = command.split_whitespace();
    let program = words.next().ok_or(CommandError::Empty)?;
    let mut child = Command::new(program)
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| CommandError::Spawn {
            program: program.to_owned(),
            source,
        })?;
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let bytes = text.as_bytes().to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&bytes);
    });
    let mut stderr = child.stderr.take().expect("stderr was piped");
    let reader = std::thread::spawn(move || {
        let mut kept = Vec::new();
        let _ = (&mut stderr).take(STDERR_KEPT).read_to_end(&mut kept);
        let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        String::from_utf8_lossy(&kept).into_owned()
    });
    let deadline = Instant::now() + timeout;
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(CommandError::TimedOut {
                    program: program.to_owned(),
                    after: timeout,
                });
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(1)),
            Err(source) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(CommandError::Spawn {
                    program: program.to_owned(),
                    source,
                });
            }
        }
    };
    let _ = writer.join();
    let stderr = reader.join().unwrap_or_default();
    let status = outcome?;
    if status.success() {
        Ok(())
    } else {
        Err(CommandError::Failed {
            program: program.to_owned(),
            status: status.code(),
            stderr,
        })
    }
}
