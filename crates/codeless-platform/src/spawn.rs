//! Starting a program the reader configured, without waiting for it.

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
