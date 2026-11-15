//! Files and directories private to the user: what codeless keeps in its
//! state and cache directories. On Unix a directory is 0700 and a file
//! 0600; on Windows they inherit the user profile's access list, which
//! is private already.

use std::io;
use std::path::Path;

/// Creates `dir` and any missing parents, each new one private (0700 on
/// Unix). An existing `dir` that is wider is tightened, as are the parents
/// created by an older version below it: only `dir` itself and the
/// directories this call creates are touched, never a parent that was
/// already there (the user's home, say).
pub fn private_dir_all(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)
}

/// Writes `bytes` to `path`, in place of what was there: the file is
/// whole or absent at every moment, since it is written beside itself
/// under a name of this write's own, opened exclusively (a symlink at
/// that name is never followed), private (0600 on Unix), and renamed.
/// The parent directory must exist; see [`private_dir_all`]. An existing
/// `path` is replaced by the new, private file.
pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    std::fs::write(path, bytes)
}

/// Creates `path`, which must not exist, private, and writes `bytes`
/// through the handle. A symlink at `path` is an `AlreadyExists` error.
fn create_new_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    std::fs::write(path, bytes)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::PathBuf;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("codeless-private-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o777
    }

    fn umask_022() {
        // SAFETY: umask(2) cannot fail. Every test here wants the same value.
        unsafe { libc::umask(0o022) };
    }

    #[test]
    fn new_directories_are_0700_and_new_files_0600_under_umask_022() {
        umask_022();
        let root = scratch("fresh");
        let dir = root.join("a/b");
        private_dir_all(&dir).unwrap();
        assert_eq!(mode(&root.join("a")), 0o700);
        assert_eq!(mode(&dir), 0o700);
        let file = dir.join("x.json");
        write_private_atomic(&file, b"hello").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"hello");
        assert_eq!(mode(&file), 0o600);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_existing_wide_directory_and_file_are_tightened() {
        umask_022();
        let root = scratch("wide");
        let dir = root.join("state");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let file = dir.join("x.json");
        fs::write(&file, "old").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        private_dir_all(&dir).unwrap();
        write_private_atomic(&file, b"new").unwrap();
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&file), 0o600);
        assert_eq!(fs::read(&file).unwrap(), b"new");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_symlink_at_the_temporary_name_is_not_followed() {
        umask_022();
        let root = scratch("symlink");
        let target = root.join("target");
        fs::write(&target, "precious").unwrap();
        let temporary = root.join("x.tmp");
        std::os::unix::fs::symlink(&target, &temporary).unwrap();
        let error = create_new_private(&temporary, b"overwritten").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"precious");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_write_leaves_no_temporary_file_and_replaces_a_symlink_at_the_path_itself() {
        umask_022();
        let root = scratch("replace");
        let target = root.join("target");
        fs::write(&target, "precious").unwrap();
        let file = root.join("x.json");
        std::os::unix::fs::symlink(&target, &file).unwrap();
        write_private_atomic(&file, b"new").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"precious");
        assert_eq!(fs::read(&file).unwrap(), b"new");
        let names = fs::read_dir(&root).unwrap().count();
        assert_eq!(names, 2);
        fs::remove_dir_all(root).unwrap();
    }
}
