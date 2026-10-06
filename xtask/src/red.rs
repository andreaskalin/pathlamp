//! `xtask red <range>`: checks that every `red:` commit in a git
//! revision range compiles and has failing tests.

use std::process::ExitCode;

pub fn run(_args: impl Iterator<Item = String>) -> ExitCode {
    ExitCode::FAILURE
}
