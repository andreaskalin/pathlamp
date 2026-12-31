//! Files and directories private to the user: what pathlamp keeps in its
//! state and cache directories. On Unix a directory is 0700 and a file
//! 0600; on Windows they inherit the user profile's access list, which
//! is private already.

use std::fs::{self, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Creates `dir` and any missing parents, each one made private (0700 on
/// Unix). A directory that exists already and is `dir` itself or lies
/// below an ancestor this call had to create is tightened to 0700; an
/// ancestor that was there before (the user's home, say) is left alone.
/// One that is not a directory, or is a symlink, is refused.
pub fn private_dir_all(dir: &Path) -> io::Result<()> {
    imp::private_dir_all(dir)
}

/// Writes `bytes` to `path`, in place of what was there: the file is
/// whole or absent at every moment, since it is written beside itself
/// under a name of this write's own, opened exclusively (a symlink at
/// that name is never followed), private (0600 on Unix), and renamed.
/// The parent directory must exist; see [`private_dir_all`]. An existing
/// `path` is replaced by the new, private file.
pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let mut last = None;
    for _ in 0..8 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let number = WRITES.fetch_add(1, Ordering::Relaxed);
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.{number}.{nanos:08x}.tmp", std::process::id()));
        let beside = path.with_file_name(name);
        match create_new_private(&beside, bytes) {
            Ok(()) => {
                let renamed = fs::rename(&beside, path);
                if renamed.is_err() {
                    let _ = fs::remove_file(&beside);
                }
                return renamed;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => {
                let _ = fs::remove_file(&beside);
                return Err(e);
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("no free temporary name")))
}

/// Writes `bytes` to a new file at `path`, private (0600 on Unix). What
/// is there already, a symlink also, stays as it is, and the answer is an
/// `AlreadyExists` error: of two that write one name at once, one does.
pub fn write_private_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    create_new_private(path, bytes)
}

/// A lock of [`lock`], held until this is dropped, and no longer than
/// the process lives.
#[derive(Debug)]
pub struct Lock(fs::File);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Takes the operating system's lock on the file at `path`, which is
/// made when it is missing, private (0600 on Unix), and never removed.
/// Waits `patience` at most for one who holds it. `None` when it is held
/// still, when `path` is a symlink or no regular file, and where locks
/// are refused (some network homes): the caller goes on without.
pub fn lock(path: &Path, patience: Duration) -> Option<Lock> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    imp::lock_file(&mut options);
    let file = options.open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let since = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(Lock(file)),
            Err(TryLockError::WouldBlock) if since.elapsed() < patience => {
                thread::sleep(Duration::from_millis(1));
            }
            Err(_) => return None,
        }
    }
}

/// Whether `path` is private to the user: on Unix, no permission bit is set
/// for the group or others; on Windows always true.
pub fn is_private(path: &Path) -> io::Result<bool> {
    imp::is_private(path)
}

/// Creates `path`, which must not exist, private, and writes `bytes`
/// through the handle. A symlink at `path` is an `AlreadyExists` error.
fn create_new_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    imp::private_file(&mut options);
    let mut file = options.open(path)?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.flush()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

#[cfg(unix)]
mod imp {
    use std::fs::{self, DirBuilder, OpenOptions};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::path::Path;

    pub fn private_file(options: &mut OpenOptions) {
        options.mode(0o600);
    }

    /// Private, and an open that follows no symlink and waits for no
    /// other end of a pipe.
    pub fn lock_file(options: &mut OpenOptions) {
        private_file(options);
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY);
    }

    pub fn is_private(path: &Path) -> io::Result<bool> {
        Ok(fs::symlink_metadata(path)?.mode() & 0o077 == 0)
    }

    pub fn private_dir_all(dir: &Path) -> io::Result<()> {
        // The first ancestor that is missing, and everything below it, is ours.
        let mut ours = Vec::new();
        let mut at = Some(dir);
        while let Some(path) = at {
            if fs::symlink_metadata(path).is_ok() {
                break;
            }
            ours.push(path);
            at = path.parent();
        }
        for path in ours.iter().rev() {
            match DirBuilder::new().mode(0o700).create(path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        let metadata = fs::symlink_metadata(dir)?;
        if !metadata.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} exists and is not a directory", dir.display()),
            ));
        }
        // The umask may have narrowed a new directory's mode, and an older
        // one may be wider: either way `dir` and what we made end up 0700.
        for path in std::iter::once(&dir).chain(ours.iter()) {
            if fs::symlink_metadata(path)?.mode() & 0o777 != 0o700 {
                fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::{self, OpenOptions};
    use std::io;
    use std::path::Path;

    pub fn private_file(_options: &mut OpenOptions) {}

    pub fn lock_file(_options: &mut OpenOptions) {}

    pub fn is_private(_path: &Path) -> io::Result<bool> {
        Ok(true)
    }

    pub fn private_dir_all(dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::PathBuf;

    use super::*;

    fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
        let handle = tempfile::Builder::new()
            .prefix(&format!("pathlamp-private-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        (handle, dir)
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
        let (_root_tmp, root) = scratch("fresh");
        let dir = root.join("a/b");
        private_dir_all(&dir).unwrap();
        assert_eq!(mode(&root.join("a")), 0o700);
        assert_eq!(mode(&dir), 0o700);
        let file = dir.join("x.json");
        write_private_atomic(&file, b"hello").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"hello");
        assert_eq!(mode(&file), 0o600);
    }

    #[test]
    fn an_existing_wide_directory_and_file_are_tightened() {
        umask_022();
        let (_root_tmp, root) = scratch("wide");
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
    }

    #[test]
    fn a_symlink_at_the_temporary_name_is_not_followed() {
        umask_022();
        let (_root_tmp, root) = scratch("symlink");
        let target = root.join("target");
        fs::write(&target, "precious").unwrap();
        let temporary = root.join("x.tmp");
        std::os::unix::fs::symlink(&target, &temporary).unwrap();
        let error = create_new_private(&temporary, b"overwritten").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"precious");
    }

    #[test]
    fn a_write_leaves_no_temporary_file_and_replaces_a_symlink_at_the_path_itself() {
        umask_022();
        let (_root_tmp, root) = scratch("replace");
        let target = root.join("target");
        fs::write(&target, "precious").unwrap();
        let file = root.join("x.json");
        std::os::unix::fs::symlink(&target, &file).unwrap();
        write_private_atomic(&file, b"new").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"precious");
        assert_eq!(fs::read(&file).unwrap(), b"new");
        let names = fs::read_dir(&root).unwrap().count();
        assert_eq!(names, 2);
    }

    #[test]
    fn a_lock_is_one_holders_until_it_is_let_go() {
        umask_022();
        let (_root_tmp, root) = scratch("lock");
        let path = root.join("x.lock");
        let held = lock(&path, Duration::from_secs(10)).expect("nobody holds it");
        assert_eq!(mode(&path), 0o600);
        let limit = Duration::from_millis(30);
        let before = std::time::Instant::now();
        assert!(lock(&path, limit).is_none());
        assert!(before.elapsed() >= limit);
        drop(held);
        assert!(lock(&path, limit).is_some());
        assert!(path.exists(), "the file stays, held or not");
    }

    #[test]
    fn a_lock_that_is_let_go_while_it_is_waited_for_is_taken() {
        let (_root_tmp, root) = scratch("lock-wait");
        let path = root.join("x.lock");
        let held = lock(&path, Duration::ZERO).expect("nobody holds it");
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(20));
                drop(held);
            });
            assert!(lock(&path, Duration::from_secs(60)).is_some());
        });
    }

    #[test]
    fn no_lock_is_taken_through_a_symlink_or_on_a_pipe() {
        let (_root_tmp, root) = scratch("lock-link");
        let target = root.join("target");
        std::os::unix::fs::symlink(&target, root.join("link.lock")).unwrap();
        assert!(lock(&root.join("link.lock"), Duration::ZERO).is_none());
        assert!(!target.exists());
        let made = std::process::Command::new("mkfifo")
            .arg(root.join("pipe.lock"))
            .status()
            .unwrap();
        assert!(made.success());
        assert!(lock(&root.join("pipe.lock"), Duration::ZERO).is_none());
    }

}
