//! Runtime directories: where a session's socket lives; the cache
//! directory, for what can be computed again (the symbol index); and the
//! state directory, for what a reader would miss (search history).
//!
//! The runtime directory is private to the user: created with mode 0700, and
//! refused when it exists but belongs to someone else or is not a
//! directory. On Windows it is a prefix in the named pipe namespace,
//! `\\.\pipe\pathlamp-<USERNAME>`, and nothing is created: each pipe
//! is private to the user by its own security descriptor (see
//! [`crate::ipc`]).

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

/// The directory for this user's session sockets, created if missing:
/// `$XDG_RUNTIME_DIR/pathlamp`; else, on macOS, `$TMPDIR/pathlamp-<uid>`;
/// else `/tmp/pathlamp-<uid>`. On Windows `\\.\pipe\pathlamp-<USERNAME>`,
/// a prefix of pipe names, not created. Reads the process environment;
/// see [`runtime_dir_in`].
pub fn runtime_dir() -> io::Result<PathBuf> {
    runtime_dir_in(|name| std::env::var_os(name))
}

/// [`runtime_dir`], reading the environment variables through `var`.
///
/// A variable that is empty or not an absolute path counts as unset,
/// as the XDG base directory specification asks. `$XDG_RUNTIME_DIR`
/// itself must exist; its `pathlamp` subdirectory is created. On
/// Windows only `USERNAME` is read, and its absence (or an empty value)
/// is an [`io::ErrorKind::NotFound`] error.
pub fn runtime_dir_in(var: impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    imp::runtime_dir_in(&var)
}

/// The directory for this user's caches, which is not created:
/// `$XDG_CACHE_HOME/pathlamp`; else `~/.cache/pathlamp`, on macOS
/// `~/Library/Caches/pathlamp`, on Windows `%LOCALAPPDATA%\pathlamp`.
/// `None` when the environment names no such place. Reads the process
/// environment; see [`cache_dir_in`].
pub fn cache_dir() -> Option<PathBuf> {
    cache_dir_in(|name| std::env::var_os(name))
}

/// [`cache_dir`], reading the environment variables through `var`. A
/// variable that is empty or not an absolute path counts as unset.
pub fn cache_dir_in(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let caches = absolute("XDG_CACHE_HOME").or_else(|| {
        let (variable, under) = imp::CACHES;
        Some(
            under
                .iter()
                .fold(absolute(variable)?, |dir, part| dir.join(part)),
        )
    })?;
    Some(caches.join("pathlamp"))
}

/// The directory for this user's state, which is not created:
/// `$XDG_STATE_HOME/pathlamp`; else `~/.local/state/pathlamp`, on macOS
/// `~/Library/Application Support/pathlamp`, on Windows
/// `%LOCALAPPDATA%\pathlamp\state`. `None` when the environment names
/// no such place; then nothing is persisted and nothing fails. Reads the
/// process environment; see [`state_dir_in`].
pub fn state_dir() -> Option<PathBuf> {
    state_dir_in(|name| std::env::var_os(name))
}

/// [`state_dir`], reading the environment variables through `var`. A
/// variable that is empty or not an absolute path counts as unset.
pub fn state_dir_in(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    absolute("XDG_STATE_HOME")
        .map(|state| state.join("pathlamp"))
        .or_else(|| {
            let (variable, under) = imp::STATE;
            Some(
                under
                    .iter()
                    .fold(absolute(variable)?, |dir, part| dir.join(part)),
            )
        })
}

#[cfg(unix)]
mod imp {
    use std::ffi::OsString;
    use std::fs::{self, DirBuilder};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    /// Whether `$TMPDIR` is consulted: on macOS it is per user.
    pub const TEMP_DIR_FROM_ENV: bool = cfg!(target_os = "macos");

    /// Where the user's caches are without `$XDG_CACHE_HOME`: the
    /// variable naming a directory, and the path under it.
    pub const CACHES: (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("HOME", &["Library", "Caches"])
    } else {
        ("HOME", &[".cache"])
    };

    /// Where the user's state is without `$XDG_STATE_HOME`: the
    /// variable naming a directory, and the path under it.
    pub const STATE: (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("HOME", &["Library", "Application Support", "pathlamp"])
    } else {
        ("HOME", &[".local", "state", "pathlamp"])
    };

    /// The runtime directory under the XDG rules.
    pub fn runtime_dir_in(var: &dyn Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
        let absolute = |name| {
            var(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let dir = match absolute("XDG_RUNTIME_DIR") {
            Some(runtime) => runtime.join("pathlamp"),
            None => {
                let base = TEMP_DIR_FROM_ENV
                    .then(|| absolute("TMPDIR"))
                    .flatten()
                    .unwrap_or_else(|| PathBuf::from("/tmp"));
                base.join(format!("pathlamp-{}", uid()))
            }
        };
        create_private(&dir)?;
        Ok(dir)
    }

    pub fn uid() -> u32 {
        // SAFETY: getuid(2) has no preconditions and cannot fail.
        unsafe { libc::getuid() }
    }

    pub fn create_private(dir: &Path) -> io::Result<()> {
        match DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return Err(io::Error::new(
                    e.kind(),
                    format!("cannot create {}: {e}", dir.display()),
                ));
            }
        }
        let metadata = fs::symlink_metadata(dir)?;
        if !metadata.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} exists and is not a directory", dir.display()),
            ));
        }
        if metadata.uid() != uid() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} belongs to another user", dir.display()),
            ));
        }
        // The umask may have narrowed the mode, or an older directory
        // may be wider: either way it ends up exactly 0700.
        if metadata.mode() & 0o777 != 0o700 {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::io;
    use std::path::PathBuf;

    pub const CACHES: (&str, &[&str]) = ("LOCALAPPDATA", &[]);

    pub const STATE: (&str, &[&str]) = ("LOCALAPPDATA", &["pathlamp", "state"]);

    /// The user's prefix in the named pipe namespace; nothing to create.
    pub fn runtime_dir_in(var: &dyn Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
        let user = var("USERNAME")
            .filter(|user| !user.is_empty())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "USERNAME is not set"))?;
        let mut dir = OsString::from(r"\\.\pipe\pathlamp-");
        dir.push(user);
        Ok(PathBuf::from(dir))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use super::*;

    /// A fresh directory under the system temporary directory.
    fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
        let handle = tempfile::Builder::new()
            .prefix(&format!("pathlamp-dirs-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        (handle, dir)
    }

    fn env<'a>(vars: &'a [(&'a str, &'a Path)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value.as_os_str().to_owned())
        }
    }

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o777
    }

    /// Where the cache lies under the home directory on this system.
    fn cache_under(home: &Path) -> PathBuf {
        if cfg!(target_os = "macos") {
            home.join("Library/Caches/pathlamp")
        } else {
            home.join(".cache/pathlamp")
        }
    }

    #[test]
    fn under_xdg_cache_home_the_cache_is_its_pathlamp_subdirectory_and_is_not_created() {
        let (_cache_tmp, cache) = scratch("cache-xdg");
        let (_home_tmp, home) = scratch("cache-xdg-home");
        let dir = cache_dir_in(env(&[("XDG_CACHE_HOME", &cache), ("HOME", &home)]));
        assert_eq!(dir, Some(cache.join("pathlamp")));
        assert!(!cache.join("pathlamp").exists());
    }

    #[test]
    fn without_xdg_cache_home_the_cache_is_under_the_home_directory() {
        let (_home_tmp, home) = scratch("cache-home");
        let dir = cache_dir_in(env(&[("HOME", &home)]));
        assert_eq!(dir, Some(cache_under(&home)));
    }

    #[test]
    fn a_relative_or_empty_xdg_cache_home_counts_as_unset() {
        let (_home_tmp, home) = scratch("cache-relative");
        for value in ["", "relative/dir"] {
            let dir = cache_dir_in(|name| match name {
                "XDG_CACHE_HOME" => Some(OsString::from(value)),
                "HOME" => Some(home.clone().into_os_string()),
                _ => None,
            });
            assert_eq!(dir, Some(cache_under(&home)), "{value:?}");
        }
    }

    #[test]
    fn with_no_home_there_is_no_cache_directory() {
        assert_eq!(cache_dir_in(|_| None), None);
        let relative = |name: &str| (name == "HOME").then(|| OsString::from("home/me"));
        assert_eq!(cache_dir_in(relative), None);
    }

    /// Where the state lies under the home directory on this system.
    fn state_under(home: &Path) -> PathBuf {
        if cfg!(target_os = "macos") {
            home.join("Library/Application Support/pathlamp")
        } else {
            home.join(".local/state/pathlamp")
        }
    }

    #[test]
    fn under_xdg_state_home_the_state_is_its_pathlamp_subdirectory_and_is_not_created() {
        let (_state_tmp, state) = scratch("state-xdg");
        let (_home_tmp, home) = scratch("state-xdg-home");
        let dir = state_dir_in(env(&[("XDG_STATE_HOME", &state), ("HOME", &home)]));
        assert_eq!(dir, Some(state.join("pathlamp")));
        assert!(!state.join("pathlamp").exists());
    }

    #[test]
    fn without_xdg_state_home_the_state_is_under_the_home_directory() {
        let (_home_tmp, home) = scratch("state-home");
        let dir = state_dir_in(env(&[("HOME", &home)]));
        assert_eq!(dir, Some(state_under(&home)));
        assert!(!state_under(&home).exists());
    }

    #[test]
    fn a_relative_or_empty_xdg_state_home_counts_as_unset() {
        let (_home_tmp, home) = scratch("state-relative");
        for value in ["", "relative/dir"] {
            let dir = state_dir_in(|name| match name {
                "XDG_STATE_HOME" => Some(OsString::from(value)),
                "HOME" => Some(home.clone().into_os_string()),
                _ => None,
            });
            assert_eq!(dir, Some(state_under(&home)), "{value:?}");
        }
    }

    #[test]
    fn with_no_home_there_is_no_state_directory() {
        assert_eq!(state_dir_in(|_| None), None);
        let relative = |name: &str| (name == "HOME").then(|| OsString::from("home/me"));
        assert_eq!(state_dir_in(relative), None);
    }

    #[test]
    fn under_xdg_runtime_dir_the_directory_is_its_pathlamp_subdirectory_with_mode_0700() {
        let (_runtime_tmp, runtime) = scratch("xdg");
        let dir = runtime_dir_in(env(&[("XDG_RUNTIME_DIR", &runtime)])).unwrap();
        assert_eq!(dir, runtime.join("pathlamp"));
        assert_eq!(mode(&dir), 0o700);
    }

    #[test]
    fn without_xdg_runtime_dir_the_directory_is_tmp_pathlamp_uid_with_mode_0700() {
        let dir = runtime_dir_in(|_| None).unwrap();
        let uid = unsafe { libc::getuid() };
        assert_eq!(dir, Path::new("/tmp").join(format!("pathlamp-{uid}")));
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(fs::metadata(&dir).unwrap().uid(), uid);
    }

    #[test]
    fn a_relative_or_empty_xdg_runtime_dir_counts_as_unset() {
        let fallback = runtime_dir_in(|_| None).unwrap();
        for value in ["", "relative/dir"] {
            let dir =
                runtime_dir_in(|name| (name == "XDG_RUNTIME_DIR").then(|| OsString::from(value)))
                    .unwrap();
            assert_eq!(dir, fallback, "{value:?}");
        }
    }

    #[test]
    fn an_existing_directory_with_a_wider_mode_is_narrowed_to_0700() {
        let (_runtime_tmp, runtime) = scratch("wide");
        let dir = runtime.join("pathlamp");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        runtime_dir_in(env(&[("XDG_RUNTIME_DIR", &runtime)])).unwrap();
        assert_eq!(mode(&dir), 0o700);
    }

    #[test]
    fn a_file_where_the_directory_belongs_is_refused() {
        let (_runtime_tmp, runtime) = scratch("file");
        fs::write(runtime.join("pathlamp"), "").unwrap();
        let error = runtime_dir_in(env(&[("XDG_RUNTIME_DIR", &runtime)])).unwrap_err();
        assert!(error.to_string().contains("not a directory"), "{error}");
    }

    #[test]
    fn a_symlink_where_the_directory_belongs_is_refused() {
        let (_runtime_tmp, runtime) = scratch("link");
        let target = runtime.join("elsewhere");
        fs::create_dir(&target).unwrap();
        std::os::unix::fs::symlink(&target, runtime.join("pathlamp")).unwrap();
        let error = runtime_dir_in(env(&[("XDG_RUNTIME_DIR", &runtime)])).unwrap_err();
        assert!(error.to_string().contains("not a directory"), "{error}");
    }

    #[test]
    fn a_missing_xdg_runtime_dir_fails_naming_the_directory() {
        let (_scratch_tmp, scratch) = scratch("missing");
        let missing = scratch.join("gone");
        let error = runtime_dir_in(env(&[("XDG_RUNTIME_DIR", &missing)])).unwrap_err();
        assert!(
            error.to_string().contains(&*missing.to_string_lossy()),
            "{error}"
        );
    }
}
