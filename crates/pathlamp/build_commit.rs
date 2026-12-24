//! What the build script asks git, apart from the script so that
//! `tests/build_commit.rs` can include it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// Where the crate is in its repository, as git's prefix.
const PREFIX: &str = "crates/pathlamp/";

/// The variables that would make git answer about another repository
/// than the one the crate is in.
const ELSEWHERE: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_NAMESPACE",
];

/// The commit of a release build from the repository. Only there is git
/// asked: a packaged crate has a `.cargo_vcs_info.json`, and may be
/// unpacked in someone else's repository. No git, or a git that fails,
/// is no commit.
pub fn ask(build: &Build) -> Answer {
    if build.profile != "release" || build.manifest_dir.join(".cargo_vcs_info.json").exists() {
        return Answer::default();
    }
    if git(build, &["rev-parse", "--show-prefix"]).as_deref() != Some(PREFIX) {
        return Answer::default();
    }
    let rev = |args: &[&str]| git(build, &[&["rev-parse", "-q", "--verify"], args].concat());
    let tag = format!("refs/tags/v{}^{{commit}}", build.version);
    let at_tag = rev(&[&tag]).is_some_and(|tagged| Some(tagged) == rev(&["HEAD"]));
    Answer {
        commit: rev(&["--short=7", "HEAD"]).filter(|_| !at_tag),
        watch: watched(build),
    }
}

/// `HEAD`, the branch it names and the packed refs, those that are
/// there: cargo runs the script at every build for a path that is not.
fn watched(build: &Build) -> Vec<PathBuf> {
    let path = |name: &str| {
        git(build, &["rev-parse", "--git-path", name]).map(|path| build.manifest_dir.join(path))
    };
    let mut watch: Vec<PathBuf> = ["HEAD", "packed-refs"]
        .into_iter()
        .filter_map(path)
        .filter(|path| path.exists())
        .collect();
    // A detached `HEAD` names no branch. A branch that is only in the
    // packed refs has no file until its next commit: the nearest
    // directory that is there changes when it gets one.
    if let Some(branch) = git(build, &["symbolic-ref", "-q", "HEAD"]).and_then(|name| path(&name)) {
        watch.extend(
            branch
                .ancestors()
                .find(|path| path.exists())
                .map(Path::to_path_buf),
        );
    }
    watch
}

/// What git says, asked in the crate's directory, without the newline.
fn git(build: &Build, args: &[&str]) -> Option<String> {
    let mut command = Command::new(build.git);
    command.current_dir(build.manifest_dir).args(args);
    for name in ELSEWHERE {
        command.env_remove(name);
    }
    let out = command.output().ok().filter(|out| out.status.success())?;
    Some(String::from_utf8(out.stdout).ok()?.trim_end().to_owned())
}
