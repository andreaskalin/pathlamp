//! `xtask publish-check`: proves the workspace packages for crates.io.

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: xtask publish-check [--metadata-only] [--root <dir>]";

pub fn run(_args: impl Iterator<Item = String>) -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::FAILURE
}

/// The metadata part: every problem found, one per line.
pub fn check_metadata(_root: &Path) -> Result<(), String> {
    Err("not implemented".into())
}
