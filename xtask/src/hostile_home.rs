//! The "hostile home": the environment `ci`, `red` and `stress` run the
//! tests in. `HOME` and `XDG_CONFIG_HOME` point into a copy of
//! `fixtures/hostile-home` (what a test writes there stays out of the
//! workspace), whose configuration declares a user command, a key
//! profile and changed options; the state and cache directories
//! are fresh empty ones. A test that reads the reader's configuration,
//! state or cache, instead of the one it sets up, fails on every machine.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

/// The fixture directory of the workspace this xtask was built from: the
/// scratch workspaces the xtask tests run it on do not have one.
fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join("hostile-home")
}

/// The variables of the hostile home, with the writable state and cache
/// directories under `scratch`.
fn vars(scratch: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = scratch.join("home");
    vec![
        ("HOME", home.clone()),
        ("XDG_CONFIG_HOME", home.join(".config")),
        ("XDG_STATE_HOME", scratch.join("state")),
        ("XDG_CACHE_HOME", scratch.join("cache")),
    ]
}

/// Copies the directory `from` to `to`, so that what a test writes
/// into its home stays out of the workspace.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("cannot make the hostile home");
    for entry in std::fs::read_dir(from).expect("cannot read the hostile home") {
        let entry = entry.expect("directory entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("cannot copy the hostile home");
        }
    }
}

/// Stub.
fn sweep(_base: &Path, _now: SystemTime) {}

/// Stub.
pub fn finish() {}

/// Runs `command` in the hostile home. The
/// scratch directories are made fresh for each call.
pub fn apply(command: &mut Command) {
    // Cargo and rustup find their directories from HOME: keep the real ones.
    for (name, dir) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
        if std::env::var_os(name).is_none()
            && let Some(real) = std::env::var_os("HOME")
        {
            command.env(name, Path::new(&real).join(dir));
        }
    }
    // Container tools keep their storage under XDG_DATA_HOME: the real one.
    if std::env::var_os("XDG_DATA_HOME").is_none()
        && let Some(real) = std::env::var_os("HOME")
    {
        command.env("XDG_DATA_HOME", Path::new(&real).join(".local/share"));
    }
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let scratch = std::env::temp_dir().join(format!(
        "codeless-hostile-home-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&scratch);
    copy(&home(), &scratch.join("home"));
    for (name, path) in vars(&scratch) {
        if name.contains("STATE") || name.contains("CACHE") {
            let _ = std::fs::create_dir_all(&path);
        }
        command.env(name, path);
    }
    command.env_remove("CODELESS_CONFIG").env_remove("CODELESS");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hostile_configuration_declares_a_command_a_key_profile_and_options() {
        let config = std::fs::read_to_string(home().join(".config/codeless/config.toml")).unwrap();
        assert!(config.contains("[commands."));
        assert!(config.contains("keys.profile"));
        assert!(config.contains("view.wrap"));
    }

    #[test]
    fn the_command_gets_home_and_the_xdg_directories_and_no_codeless_variables() {
        let mut command = Command::new("true");
        apply(&mut command);
        let set = |name: &str| {
            command
                .get_envs()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.map(PathBuf::from))
        };
        for name in [
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
        ] {
            assert!(matches!(set(name), Some(Some(_))), "{name}");
        }
        assert_eq!(set("CODELESS_CONFIG"), Some(None));
        assert_eq!(set("CODELESS"), Some(None));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "codeless-xtask-sweep-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make(base: &Path, name: &str, age: Duration) -> PathBuf {
        let dir = base.join(name);
        std::fs::create_dir_all(dir.join("home")).unwrap();
        std::fs::File::open(&dir)
            .unwrap()
            .set_modified(SystemTime::now() - age)
            .unwrap();
        dir
    }

    #[test]
    fn a_hostile_home_older_than_a_day_is_swept_and_a_fresh_one_is_not() {
        let base = scratch("old-fresh");
        let day = Duration::from_secs(24 * 60 * 60);
        let old = make(&base, "codeless-hostile-home-111-0", day * 2);
        let fresh = make(
            &base,
            "codeless-hostile-home-222-0",
            Duration::from_secs(60),
        );
        let other = make(&base, "codeless-hostile-homes-333", day * 2);
        sweep(&base, SystemTime::now());
        assert!(!old.exists());
        assert!(fresh.exists());
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn finish_removes_the_homes_this_process_made() {
        let mut command = Command::new("true");
        apply(&mut command);
        let home = command
            .get_envs()
            .find(|(n, _)| *n == "XDG_STATE_HOME")
            .and_then(|(_, v)| v.map(PathBuf::from))
            .unwrap();
        let scratch = home.parent().unwrap().to_path_buf();
        assert!(scratch.exists());
        finish();
        assert!(!scratch.exists());
    }
}
