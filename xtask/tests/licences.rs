//! Licence policy and THIRD-PARTY completeness, against scratch workspaces.
//!
//! Each scratch workspace has one local path dependency whose manifest merely
//! *declares* a licence, so no network or registry access is needed. The
//! scratch `deny.toml` is a copy of the real one. Advisory checks need the
//! RustSec database (network), so scratch runs pass `--deny-checks
//! licenses,bans`; the real `cargo xtask deny` runs the full `cargo deny check`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DENY_CHECKS: [&str; 2] = ["--deny-checks", "licenses,bans"];

struct Scratch(tempfile::TempDir);

impl Scratch {
    /// A workspace-less package depending on `dep_name`, a path dependency
    /// outside any workspace that declares `dep_licence`.
    fn with_dependency(dep_name: &str, dep_licence: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix("xtask-licences-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let dep = dir.join("dep");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dep.join("src")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
                 license = \"MIT\"\npublish = false\n\n\
                 [dependencies]\n{dep_name} = {{ path = \"dep\" }}\n"
            ),
        )
        .unwrap();
        fs::write(dir.join("src/lib.rs"), "").unwrap();
        fs::write(
            dep.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{dep_name}\"\nversion = \"1.2.3\"\nedition = \"2024\"\n\
                 license = \"{dep_licence}\"\n"
            ),
        )
        .unwrap();
        fs::write(dep.join("src/lib.rs"), "").unwrap();
        fs::copy(real_root().join("deny.toml"), dir.join("deny.toml")).unwrap();
        let lock = Command::new(env!("CARGO"))
            .current_dir(&dir)
            .args(["generate-lockfile", "--offline"])
            .output()
            .unwrap();
        assert!(lock.status.success(), "{lock:?}");
        Scratch(tmp)
    }

    fn xtask(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .arg("--root")
            .arg(self.0.path())
            .output()
            .unwrap()
    }

    fn write_third_party(&self, rows: &[&str]) {
        let mut text =
            String::from("# Third-party\n\n| Crate | Version | Licence |\n|---|---|---|\n");
        for row in rows {
            text.push_str(&format!("| {row} |\n"));
        }
        text.push_str("\n## Ported code\n\n| markless | MIT |\n");
        fs::write(self.0.path().join("THIRD-PARTY.md"), text).unwrap();
    }
}

fn real_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn all_output(out: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn deny_fails_on_gpl_dependency_naming_crate_and_licence() {
    let scratch = Scratch::with_dependency("gpl-fixture", "GPL-3.0-only");
    let out = scratch.xtask(&["deny", DENY_CHECKS[0], DENY_CHECKS[1]]);
    assert!(!out.status.success(), "{}", all_output(&out));
    let text = all_output(&out);
    assert!(text.contains("gpl-fixture"), "{text}");
    assert!(text.contains("GPL-3.0-only"), "{text}");
}

#[test]
fn deny_passes_when_dependency_licence_is_allowed() {
    let scratch = Scratch::with_dependency("mit-fixture", "MIT OR Apache-2.0");
    let out = scratch.xtask(&["deny", DENY_CHECKS[0], DENY_CHECKS[1]]);
    assert!(out.status.success(), "{}", all_output(&out));
}

#[test]
fn deny_rejects_mpl_unless_the_crate_is_a_named_exception() {
    let scratch = Scratch::with_dependency("mpl-fixture", "MPL-2.0");
    let out = scratch.xtask(&["deny", DENY_CHECKS[0], DENY_CHECKS[1]]);
    assert!(!out.status.success(), "{}", all_output(&out));
    let text = all_output(&out);
    assert!(
        text.contains("mpl-fixture") && text.contains("MPL-2.0"),
        "{text}"
    );

    let path = scratch.0.path().join("deny.toml");
    let policy = fs::read_to_string(&path).unwrap();
    // Beside the exceptions there are.
    let excepted = policy.replacen(
        "exceptions = [",
        "exceptions = [\n{ allow = [\"MPL-2.0\"], crate = \"mpl-fixture\" },",
        1,
    );
    assert_ne!(
        policy, excepted,
        "real deny.toml must have `exceptions = [`"
    );
    fs::write(&path, excepted).unwrap();
    let out = scratch.xtask(&["deny", DENY_CHECKS[0], DENY_CHECKS[1]]);
    assert!(out.status.success(), "{}", all_output(&out));
}

/// The licence that mathra declares: its own, and that of the font in it.
const WITH_A_FONT: &str = "(MIT OR Apache-2.0) AND OFL-1.1";

/// The font's licence is let through for the crate that has the font, by
/// name (P120), and for no other.
#[test]
fn deny_lets_the_licence_of_a_font_through_for_mathra_alone() {
    for (name, passes) in [("mathra", true), ("font-fixture", false)] {
        let scratch = Scratch::with_dependency(name, WITH_A_FONT);
        // The exception may name the version too.
        for file in ["dep/Cargo.toml", "Cargo.lock"] {
            let path = scratch.0.path().join(file);
            let text = fs::read_to_string(&path).unwrap();
            fs::write(&path, text.replace("\"1.2.3\"", "\"1.12.0\"")).unwrap();
        }
        let out = scratch.xtask(&["deny", DENY_CHECKS[0], DENY_CHECKS[1]]);
        let text = all_output(&out);
        assert_eq!(out.status.success(), passes, "{name}: {text}");
        assert!(passes || text.contains("OFL-1.1"), "{text}");
    }
}

#[test]
fn third_party_fails_naming_a_dependency_missing_from_the_file() {
    let scratch = Scratch::with_dependency("some-dep", "MIT");
    scratch.write_third_party(&[]);
    let out = scratch.xtask(&["third-party"]);
    assert!(!out.status.success(), "{}", all_output(&out));
    assert!(
        all_output(&out).contains("some-dep"),
        "{}",
        all_output(&out)
    );
}

#[test]
fn third_party_passes_when_every_dependency_is_listed() {
    let scratch = Scratch::with_dependency("some-dep", "MIT");
    scratch.write_third_party(&["`some-dep` | 1.2.3 | MIT"]);
    let out = scratch.xtask(&["third-party"]);
    assert!(out.status.success(), "{}", all_output(&out));
}

#[test]
fn third_party_fails_naming_a_listed_crate_that_is_no_longer_a_dependency() {
    let scratch = Scratch::with_dependency("some-dep", "MIT");
    scratch.write_third_party(&["some-dep | 1.2.3 | MIT", "gone-crate | 0.1.0 | MIT"]);
    let out = scratch.xtask(&["third-party"]);
    assert!(!out.status.success(), "{}", all_output(&out));
    assert!(
        all_output(&out).contains("gone-crate"),
        "{}",
        all_output(&out)
    );
}

#[test]
fn third_party_fails_when_the_file_is_missing() {
    let scratch = Scratch::with_dependency("some-dep", "MIT");
    let out = scratch.xtask(&["third-party"]);
    assert!(!out.status.success());
}

#[test]
fn real_workspace_third_party_file_is_complete() {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("third-party")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", all_output(&out));
}

/// Gives the scratch workspace the binary crate directory that opts it
/// in to the acknowledgements check, and a `LICENSE`.
fn with_binary_crate(scratch: &Scratch) -> PathBuf {
    fs::create_dir_all(scratch.0.path().join("crates/pathlamp")).unwrap();
    fs::write(
        scratch.0.path().join("LICENSE"),
        "MIT License\n\nCopyright (c) Owner\n",
    )
    .unwrap();
    scratch.0.path().join("crates/pathlamp/acknowledgements.md")
}

fn bless(scratch: &Scratch) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["third-party", "--root"])
        .arg(scratch.0.path())
        .env("XTASK_BLESS", "1")
        .output()
        .unwrap()
}

#[test]
fn third_party_fails_when_the_acknowledgements_file_is_missing_or_stale_and_passes_after_generating()
 {
    let scratch = Scratch::with_dependency("some-dep", "MIT");
    let file = with_binary_crate(&scratch);
    scratch.write_third_party(&["some-dep | 1.2.3 | MIT"]);
    let out = scratch.xtask(&["third-party"]);
    assert!(!out.status.success(), "{}", all_output(&out));
    assert!(all_output(&out).contains("acknowledgements.md"));

    let out = bless(&scratch);
    assert!(out.status.success(), "{}", all_output(&out));
    let generated = fs::read_to_string(&file).unwrap();
    assert!(generated.contains("Copyright (c) Owner"), "{generated}");
    assert!(generated.contains("some-dep"), "{generated}");
    let out = scratch.xtask(&["third-party"]);
    assert!(out.status.success(), "{}", all_output(&out));
}

#[test]
fn third_party_fails_when_a_dependency_is_added_without_regenerating() {
    let scratch = Scratch::with_dependency("some-dep", "MIT");
    let file = with_binary_crate(&scratch);
    scratch.write_third_party(&["some-dep | 1.2.3 | MIT"]);
    assert!(bless(&scratch).status.success());
    // The committed file no longer matches THIRD-PARTY.md.
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("some-dep", "other-dep")).unwrap();
    let out = scratch.xtask(&["third-party"]);
    assert!(!out.status.success(), "{}", all_output(&out));
    assert!(
        all_output(&out).contains("other-dep"),
        "{}",
        all_output(&out)
    );
}
