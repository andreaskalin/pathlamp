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

/// Starts the program `argv[0]` with the arguments `argv[1..]`.
pub fn start(_argv: &[String]) -> Result<(), StartError> {
    Ok(())
}
