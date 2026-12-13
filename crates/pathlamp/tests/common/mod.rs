//! What every test that starts the `codeless` binary shares: a
//! [`Command`] whose environment is isolated from the reader's own, so
//! that a `~/.config/codeless/config.toml`, the state or the cache of
//! the person running the tests can neither make a test pass nor fail.
//!
//! `HOME` is a fresh directory of its own (nothing in it until the
//! binary writes there); `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and
//! `XDG_CACHE_HOME` are removed, so that every directory follows from
//! `HOME`; `CODELESS_CONFIG`, `CODELESS`, `VISUAL` and `EDITOR` are
//! removed. A test that wants one of them sets it afterwards with
//! `.env(..)`, which wins.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

/// The directories [`sweep`] removes in the target directory's scratch
/// area: what [`fresh_home`] makes, `pathlamp-test-home-<pid>`.
const HOME_PREFIX: &str = "pathlamp-test-home-";

/// How old a directory must be before the sweep removes it. No test run
/// lasts a day, so an older one is never another process's, still running.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// Removes the directories in `base` that are named `prefix` and then
/// digits and dashes, and were last modified more than a day before
/// `now`. Only real directories go: a symlink, a file or a directory
/// with another name stays. Errors are ignored, since another process may
/// sweep the same directory.
pub fn sweep(base: &Path, prefix: &str, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(prefix)) else {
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

/// The variables of the reader's environment that the binary reads and
/// that [`isolate`] removes.
const REMOVED: [&str; 6] = [
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "CODELESS_CONFIG",
    "CODELESS",
    "VISUAL",
];

/// A path for a `HOME` that no other call in this process has, and
/// that does not exist until something writes there.
///
/// The homes are shared by the processes the tests start, which may
/// outlive the test that made the command, so no handle could remove
/// them: they go under `CARGO_TARGET_TMPDIR`, as a process-wide fixture
/// does, and nothing is left in the temp directory. The first call in a
/// process sweeps the old homes of earlier runs.
pub fn fresh_home() -> PathBuf {
    static SWEPT: Once = Once::new();
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
    SWEPT.call_once(|| sweep(base, HOME_PREFIX, SystemTime::now()));
    static NEXT: AtomicU32 = AtomicU32::new(0);
    base.join(format!("pathlamp-test-home-{}", std::process::id()))
        .join(NEXT.fetch_add(1, Ordering::Relaxed).to_string())
}

/// Gives `command` the isolated environment.
pub fn isolate(command: &mut Command) -> &mut Command {
    for name in REMOVED {
        command.env_remove(name);
    }
    command.env_remove("EDITOR").env("HOME", fresh_home())
}

/// The `codeless` binary, in an isolated environment.
pub fn codeless() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pathlamp"));
    isolate(&mut command);
    command
}

/// `program` (a path), in an isolated environment.
pub fn command(program: impl AsRef<Path>) -> Command {
    let mut command = Command::new(program.as_ref());
    isolate(&mut command);
    command
}
