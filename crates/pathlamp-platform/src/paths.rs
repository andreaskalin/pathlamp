//! The form in which a path is shown, copied and given to other programs.

use std::io;
use std::path::{Path, PathBuf};

use crate::os::Os;

/// The plain form of `path` on `os`, where it names the same file.
pub fn plain_on(_os: Os, path: &str) -> String {
    path.to_owned()
}

/// `std::fs::canonicalize` with its result in the plain form.
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    std::fs::canonicalize(path)
}
