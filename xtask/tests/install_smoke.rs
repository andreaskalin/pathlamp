//! `scripts/install-smoke.sh` with a cargo that installs nothing but a
//! `pathlamp` which answers what the test says, to see which answers to
//! `--version` it accepts.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// `cargo install ... --root DIR`: `DIR/bin/pathlamp` prints
/// `$FAKE_VERSION`.
const CARGO: &str = r#"#!/bin/sh
while [ $# -gt 0 ]; do
    case $1 in --root) root=$2 ;; esac
    shift
done
mkdir -p "$root/bin"
printf '#!/bin/sh\nprintf "%%s\\n" "$FAKE_VERSION"\n' >"$root/bin/pathlamp"
chmod +x "$root/bin/pathlamp"
"#;

/// The script run in `mode`, expecting 1.2.3, where the installed
/// binary answers `version`.
fn smoke(mode: &[&str], version: &str) -> Output {
    let tmp = tempfile::Builder::new()
        .prefix("xtask-install-smoke-")
        .tempdir()
        .unwrap();
    let cargo = tmp.path().join("cargo");
    fs::write(&cargo, CARGO).unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&cargo)
        .status()
        .unwrap();
    assert!(status.success());
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/install-smoke.sh");
    let path = std::env::var_os("PATH").unwrap();
    let path = std::env::join_paths(
        std::iter::once(tmp.path().to_path_buf()).chain(std::env::split_paths(&path)),
    )
    .unwrap();
    Command::new("sh")
        .arg(script)
        .args(mode)
        .args(["--expect", "1.2.3"])
        .env("PATH", path)
        .env("FAKE_VERSION", version)
        .output()
        .unwrap()
}

const PATH_MODE: &[&str] = &["--path", "crates/pathlamp"];
const REGISTRY_MODE: &[&str] = &["--registry"];

#[track_caller]
fn assert_accepted(mode: &[&str], version: &str) {
    let out = smoke(mode, version);
    assert!(out.status.success(), "{mode:?}, {version:?}: {out:?}");
}

#[track_caller]
fn assert_rejected(mode: &[&str], version: &str) {
    let out = smoke(mode, version);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && stderr.contains("install-smoke: expected"),
        "{mode:?}, {version:?}: {out:?}"
    );
}

#[test]
fn a_build_from_a_path_may_say_its_commit() {
    assert_accepted(PATH_MODE, "pathlamp 1.2.3 (3f2a91c)");
    assert_accepted(PATH_MODE, "pathlamp 1.2.3 (3f2a91c04b)");
}

#[test]
fn the_version_alone_is_accepted_from_a_path_and_from_the_registry() {
    assert_accepted(PATH_MODE, "pathlamp 1.2.3");
    assert_accepted(REGISTRY_MODE, "pathlamp 1.2.3");
}

#[test]
fn the_published_crate_says_the_version_alone() {
    assert_rejected(REGISTRY_MODE, "pathlamp 1.2.3 (3f2a91c)");
}

#[test]
fn a_build_from_a_path_says_nothing_but_the_version_and_a_commit() {
    for version in [
        "pathlamp 1.2.4",
        "pathlamp 1.2.4 (3f2a91c)",
        "pathlamp 1.2.30",
        "pathlamp 1.2.3 ()",
        "pathlamp 1.2.3 (3f2a91c+)",
        "pathlamp 1.2.3 (3f2a9)",
        "pathlamp 1.2.3 (unknown)",
        "pathlamp 1.2.3 (3f2a91c) and more",
        "pathlamp 1.2.3-rc1",
    ] {
        assert_rejected(PATH_MODE, version);
    }
}
