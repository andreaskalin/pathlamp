//! A session tells which of a project's settings files were left out,
//! once each: to its client, or as each turn settles to what the client
//! gave it ([`Session::set_left_out_teller`]).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[cfg(unix)]
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{LeftOut, Session};
use serde_json::json;

/// A directory with `a.md`, `b.md` and an `.editorconfig` too large to
/// be read.
fn directory() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-core-left-out-")
        .tempdir()
        .unwrap();
    let dir = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
    for name in ["a.md", "b.md"] {
        std::fs::write(dir.join(name), "text\n").unwrap();
    }
    let settings = vec![b'#'; (1 << 20) + 1];
    std::fs::write(dir.join(".editorconfig"), settings).unwrap();
    (temp, dir)
}

fn open(session: &mut Session, file: &Path) {
    session
        .dispatch("doc.open", json!({ "path": file }))
        .unwrap();
}

/// Those of the files `left_out` that are in `dir`: a test beside this
/// one leaves out its own.
fn in_dir(left_out: Vec<LeftOut>, dir: &Path) -> Vec<PathBuf> {
    left_out
        .into_iter()
        .map(|file| file.path)
        .filter(|path| path.starts_with(dir))
        .collect()
}

#[test]
fn the_client_is_told_of_each_file_once() {
    let (_temp, dir) = directory();
    let mut session = Session::new();
    open(&mut session, &dir.join("a.md"));
    let settings = dir.join(".editorconfig");
    assert_eq!(in_dir(session.take_left_out(), &dir), [settings]);
    open(&mut session, &dir.join("b.md"));
    assert!(in_dir(session.take_left_out(), &dir).is_empty());
}

static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[test]
fn a_teller_is_told_when_the_command_has_run_and_the_client_is_not() {
    let (_temp, dir) = directory();
    let mut session = Session::new();
    session.set_left_out_teller(|line| TOLD.lock().unwrap().push(line.to_owned()));
    open(&mut session, &dir.join("a.md"));
    open(&mut session, &dir.join("b.md"));
    let told = std::mem::take(&mut *TOLD.lock().unwrap());
    let settings = dir.join(".editorconfig");
    let named = told
        .iter()
        .filter(|line| line.contains(settings.to_str().unwrap()));
    assert_eq!(named.count(), 1, "{told:?}");
    assert!(in_dir(session.take_left_out(), &dir).is_empty());
}

/// `PATHLAMP_CONFIG=/dev/null` says that there is no configuration.
#[cfg(unix)]
#[test]
fn guard_the_null_device_is_no_configuration_and_no_issue() {
    let loaded = load(ConfigSpec {
        file: Some("/dev/null".into()),
        ..ConfigSpec::default()
    });
    assert_eq!(loaded.issues, []);
}
