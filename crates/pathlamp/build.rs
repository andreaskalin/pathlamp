//! Says which commit a release build from the repository was built on.

use std::env;
use std::ffi::OsStr;
use std::path::PathBuf;

mod build_commit;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let var = |name| env::var(name).unwrap_or_default();
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let answer = build_commit::ask(&build_commit::Build {
        profile: &var("PROFILE"),
        manifest_dir: &manifest_dir,
        version: &var("CARGO_PKG_VERSION"),
        git: OsStr::new("git"),
    });
    for path in answer.watch {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    if let Some(commit) = answer.commit {
        println!("cargo::rustc-env=PATHLAMP_BUILD_COMMIT={commit}");
    }
}
