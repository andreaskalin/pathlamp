//! Loading the configuration file at startup. A broken file never
//! prevents startup: every problem becomes an [`ConfigIssue`] that names
//! the file and the line, and the options it does not affect keep the
//! next-lower layer's value, the built-in default.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use codeless_config::Options;

/// One problem found while loading a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
    pub file: PathBuf,
    /// The 1-based line, when the problem is on one (not when the file
    /// could not be read).
    pub line: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for ConfigIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// The options after loading, and what went wrong on the way.
pub struct ConfigLoad {
    pub options: Options,
    pub issues: Vec<ConfigIssue>,
}

/// The built-in defaults with the file at `path` applied. No path, or
/// no file there, is no configuration and no issue.
pub fn load(path: Option<&Path>) -> ConfigLoad {
    let mut options = Options::builtin();
    let mut issues = Vec::new();
    if let Some(path) = path {
        match fs::read_to_string(path) {
            Ok(text) => {
                issues.extend(
                    options
                        .apply_toml(&text)
                        .into_iter()
                        .map(|issue| ConfigIssue {
                            file: path.to_path_buf(),
                            line: Some(issue.line),
                            message: issue.message,
                        }),
                )
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => issues.push(ConfigIssue {
                file: path.to_path_buf(),
                line: None,
                message: error.to_string(),
            }),
        }
    }
    ConfigLoad { options, issues }
}
