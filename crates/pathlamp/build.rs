//! Says which commit a release build from the repository was built on.

use std::ffi::OsStr;
use std::path::Path;

mod build_commit;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // A stub: the answer is not yet given to the crate.
    let answer = build_commit::ask(&build_commit::Build {
        profile: "",
        manifest_dir: Path::new(""),
        version: "",
        git: OsStr::new("git"),
    });
    let _ = (answer.commit, answer.watch);
}
