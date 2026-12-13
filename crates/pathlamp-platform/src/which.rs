//! Finding a program on `PATH`, in the one place that decides it is
//! never found through the working directory.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The executable file named `program` in the absolute directories of
/// `path` (a `PATH` value), in order. A relative or empty entry would be
/// the working directory's: skipped. `program` is taken as a bare name;
/// the caller has checked it.
pub(crate) fn find_in_dirs(program: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

/// Whether `path` is a file this process may run.
pub(crate) fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}
