//! What the build script asks git, apart from the script so that
//! `tests/build_commit.rs` can include it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The build that is asking.
pub struct Build<'a> {
    /// Cargo's `PROFILE`: `release` or `debug`.
    pub profile: &'a str,
    /// The directory of the crate's manifest.
    pub manifest_dir: &'a Path,
    /// The crate's version, without the `v` of its tag.
    pub version: &'a str,
    /// The git program to run.
    pub git: &'a OsStr,
}

/// What to say, and when to ask again.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// The short commit, or `None` for the version alone.
    pub commit: Option<String>,
    /// The paths whose change makes the answer stale.
    pub watch: Vec<PathBuf>,
}

pub fn ask(build: &Build) -> Answer {
    // A stub.
    let _ = (build.profile, build.manifest_dir, build.version, build.git);
    Answer::default()
}
