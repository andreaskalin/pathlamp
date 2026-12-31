//! The "hostile home": the environment `ci`, `red` and `stress` run the
//! tests in. `HOME` and `XDG_CONFIG_HOME` point into a copy of
//! `fixtures/hostile-home` (what a test writes there stays out of the
//! workspace), whose configuration declares a user command, a key
//! profile and changed options; the state and cache directories
//! are fresh empty ones. A test that reads the reader's configuration,
//! state or cache, instead of the one it sets up, fails on every machine.
//!
//! The names of the pane xtask was started in are taken away as well
//! ([`leave_the_pane`]), here and from what `scripts`, `bench` and
//! `smoke` start, so that no test writes in a pane somebody works in.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, Once};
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

const PREFIX: &str = "pathlamp-hostile-home-";

/// How old a directory must be before the sweep removes it. No run lasts
/// a day, so an older one is never another process's, still running.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// The directories this process made, for [`finish`].
static MADE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Removes the directories in `base` named `pathlamp-hostile-home-` and
/// then digits and dashes that were last modified more than a day before
/// `now`. Only real directories go (never a symlink); errors are ignored,
/// since another process may sweep the same one.
fn sweep(base: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(PREFIX)) else {
            continue;
        };
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit() || c == '-') {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let stale = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > STALE);
        if meta.is_dir() && stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Removes the hostile homes this process made. Called when the run
/// they were made for has finished.
pub fn finish() {
    let made = std::mem::take(&mut *MADE.lock().unwrap_or_else(|e| e.into_inner()));
    for dir in made {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// What the names of the variables of zellij's, tmux's and kitty's panes
/// and sockets begin with.
const PANES: [&str; 3] = ["ZELLIJ", "TMUX", "KITTY_"];

/// Takes from `command` every variable of this process that tells of a
/// pane or a socket of zellij, tmux or kitty. One that `command` is to
/// have is set after this.
pub fn leave_the_pane(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if PANES.iter().any(|family| text.starts_with(family)) {
            command.env_remove(&name);
        }
    }
}

/// Keeps cargo's and rustup's directories for a `command` that gets
/// another HOME: both find them from it.
pub fn keep_the_toolchain(command: &mut Command) {
    for (name, dir) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
        if std::env::var_os(name).is_none()
            && let Some(real) = std::env::var_os("HOME")
        {
            command.env(name, Path::new(&real).join(dir));
        }
    }
}

/// Runs `command` in the hostile home, and in no pane. The
/// scratch directories are made fresh for each call.
pub fn apply(command: &mut Command) {
    leave_the_pane(command);
    keep_the_toolchain(command);
    // Container tools keep their storage under XDG_DATA_HOME: the real one.
    if std::env::var_os("XDG_DATA_HOME").is_none()
        && let Some(real) = std::env::var_os("HOME")
    {
        command.env("XDG_DATA_HOME", Path::new(&real).join(".local/share"));
    }
    static SWEPT: Once = Once::new();
    SWEPT.call_once(|| sweep(&std::env::temp_dir(), SystemTime::now()));
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let scratch = std::env::temp_dir().join(format!(
        "pathlamp-hostile-home-{}-{}",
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
    // Recorded once it is whole, so that a `finish` on another thread
    // never removes it half-made, to see it filled again afterwards.
    MADE.lock().unwrap_or_else(|e| e.into_inner()).push(scratch);
    command.env_remove("PATHLAMP_CONFIG").env_remove("PATHLAMP");
}

/// `finish` removes every home of the process, so the tests that
/// make one, or finish them, take turns.
#[cfg(test)]
pub(crate) static TURN: Mutex<()> = Mutex::new(());

/// Removes the homes of this process in its turn. A test that only reads
/// a command `apply` made calls it, so that no home is left in the temp
/// directory whatever order the tests run in.
#[cfg(test)]
pub(crate) fn finish_in_turn() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    finish();
}

/// Runs the test `name` of this program again, in a process that has
/// names of a pane set, and fails when a command that `command` makes
/// there would hand one of them on.
#[cfg(test)]
pub(crate) fn assert_leaves_the_pane(name: &str, command: impl FnOnce() -> Command) {
    const NAMES: [&str; 6] = [
        "ZELLIJ",
        "ZELLIJ_OF_THE_FUTURE",
        "TMUX",
        "TMUX_OF_THE_FUTURE",
        "KITTY_LISTEN_ON",
        "KITTY_OF_THE_FUTURE",
    ];
    const INSIDE: &str = "XTASK_TEST_FROM_A_PANE";
    if std::env::var_os(INSIDE).is_some() {
        let command = command();
        let removed = |name: &str| command.get_envs().any(|(n, v)| n == name && v.is_none());
        let kept: Vec<_> = NAMES.into_iter().filter(|name| !removed(name)).collect();
        assert_eq!(kept, Vec::<&str>::new());
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env(INSIDE, "1")
        .envs(NAMES.map(|name| (name, "/nonexistent/no-such-pane")))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hostile_configuration_declares_a_command_a_key_profile_and_options() {
        let config = std::fs::read_to_string(home().join(".config/pathlamp/config.toml")).unwrap();
        assert!(config.contains("[commands."));
        assert!(config.contains("keys.profile"));
        assert!(config.contains("view.wrap"));
    }

    #[test]
    fn the_command_gets_home_and_the_xdg_directories_and_no_pathlamp_variables() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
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
        assert_eq!(set("PATHLAMP_CONFIG"), Some(None));
        assert_eq!(set("PATHLAMP"), Some(None));
        finish();
    }

    fn scratch(name: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("pathlamp-xtask-sweep-{name}-"))
            .tempdir()
            .unwrap()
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
        let tmp = scratch("old-fresh");
        let base = tmp.path();
        let day = Duration::from_secs(24 * 60 * 60);
        let old = make(base, "pathlamp-hostile-home-111-0", day * 2);
        let fresh = make(base, "pathlamp-hostile-home-222-0", Duration::from_secs(60));
        let other = make(base, "pathlamp-hostile-homes-333", day * 2);
        sweep(base, SystemTime::now());
        assert!(!old.exists());
        assert!(fresh.exists());
        assert!(other.exists());
    }

    #[test]
    fn finish_removes_the_homes_this_process_made() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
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
