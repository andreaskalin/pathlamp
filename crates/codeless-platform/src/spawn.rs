//! Starting a program the reader configured: without waiting for it
//! ([`start`]), or owning its standard streams ([`run`]).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

/// Why [`start`] did not start the program.
#[derive(Debug)]
pub enum StartError {
    /// There is no program to start.
    Empty,
    /// The program could not be started.
    Spawn {
        program: String,
        source: std::io::Error,
    },
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Empty => f.write_str("there is no program to start"),
            StartError::Spawn { program, source } => {
                write!(f, "cannot start `{program}`: {source}")
            }
        }
    }
}

impl std::error::Error for StartError {}

/// Starts the program `argv[0]` with the arguments `argv[1..]`, and
/// returns without waiting for it.
///
/// There is no shell: every element of `argv` is one argument, exactly
/// as given, whatever it holds. The program reads nothing on its
/// standard input, and its standard output and error go nowhere, so it
/// cannot draw over the terminal. On a Unix it gets a process group of
/// its own: a hangup or an interrupt of the terminal is not sent to it,
/// and it outlives the caller.
///
/// A detached thread waits for the program, so that it is reaped when
/// it ends; nothing else waits. Only a failure to start is an error.
pub fn start(argv: &[String]) -> Result<(), StartError> {
    use std::process::{Command, Stdio};

    let (program, arguments) = argv.split_first().ok_or(StartError::Empty)?;
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().map_err(|source| StartError::Spawn {
        program: program.clone(),
        source,
    })?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// What a program run with [`run`] reads on its standard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Nothing: its first read is the end.
    Closed,
    /// These bytes, then the end.
    Bytes(Vec<u8>),
    /// codeless's own standard input.
    Inherit,
}

/// Where a standard output stream of a program run with [`run`] goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Into the [`Finished`] result, up to the limit.
    Capture,
    /// codeless's own stream.
    Inherit,
}

/// A program to [`run`].
#[derive(Debug, Clone)]
pub struct RunSpec {
    /// The program, found already ([`resolve`]).
    pub program: PathBuf,
    /// Its arguments, one element each.
    pub args: Vec<String>,
    /// Variables to set (`Some`) or remove (`None`) in the environment
    /// it inherits from codeless.
    pub env: Vec<(OsString, Option<OsString>)>,
    pub stdin: Input,
    pub stdout: Output,
    pub stderr: Output,
    /// The most bytes kept of each captured stream; the rest is read
    /// and dropped.
    pub limit: usize,
}

/// A captured stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Captured {
    /// At most the limit.
    pub bytes: Vec<u8>,
    /// The program wrote more than the limit.
    pub truncated: bool,
}

/// A program that has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// Its exit code; `None` when a signal ended it.
    pub code: Option<i32>,
    /// The signal that ended it, on a Unix.
    pub signal: Option<i32>,
    pub stdout: Captured,
    pub stderr: Captured,
}

/// A program started by [`run`].
#[derive(Debug)]
pub struct Running {}

impl Running {
    /// Its process id.
    pub fn pid(&self) -> u32 {
        todo!()
    }

    /// Its process group, on a Unix: its own, numbered as its pid.
    pub fn group(&self) -> Option<u32> {
        todo!()
    }

    /// Waits for it to end and for its streams to close.
    pub fn wait(self) -> io::Result<Finished> {
        todo!()
    }
}

/// Starts `spec.program` with its standard streams as `spec` says, in a
/// process group of its own on a Unix, and returns without waiting. As
/// with [`start`] there is no shell. Its stdin is written, and its
/// captured streams read, each on a thread of its own, so a program
/// that fills a pipe never blocks the others.
pub fn run(_spec: RunSpec) -> Result<Running, StartError> {
    todo!()
}

/// Finds the program `run` names: `~/…` under `home`, an absolute path
/// as written, and a bare name in the absolute directories of `path` in
/// order. A relative path with a directory in it, and a relative or
/// empty entry of `path`, would be the working directory's: never
/// searched. `None` when no executable file is found.
pub fn resolve(_program: &str, _home: Option<&Path>, _path: Option<&OsStr>) -> Option<PathBuf> {
    todo!()
}
