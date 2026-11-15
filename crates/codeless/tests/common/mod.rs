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
use std::sync::atomic::{AtomicU32, Ordering};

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
pub fn fresh_home() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::env::temp_dir()
        .join(format!("codeless-test-home-{}", std::process::id()))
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
    let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
    isolate(&mut command);
    command
}

/// `program` (a path), in an isolated environment.
pub fn command(program: impl AsRef<Path>) -> Command {
    let mut command = Command::new(program.as_ref());
    isolate(&mut command);
    command
}

/// Stub.
pub fn sweep(_base: &Path, _prefix: &str, _now: std::time::SystemTime) {}
