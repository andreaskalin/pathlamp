//! `user.open_with` of a file by its Windows short name (`ALONGN~1.THE`
//! for `a long name.theme`): the short name cuts the extension, so the
//! typed name does not say what would be opened. Nothing is ever opened
//! here: the shell's open is replaced by one that records its calls.

#![cfg(windows)]

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use pathlamp_core::{Opener, Session};
use serde_json::json;

/// The short form of `path` as `cmd.exe` gives it (`%~sI`): the path
/// itself where the volume has no short names.
fn short_name(path: &Path) -> PathBuf {
    // The command line as `cmd.exe` reads it, not quoted again.
    let output = Command::new("cmd")
        .raw_arg(format!(
            "/d /c for %I in (\"{}\") do @echo %~sI",
            path.display()
        ))
        .output()
        .expect("cmd.exe runs");
    assert!(output.status.success(), "{output:?}");
    PathBuf::from(String::from_utf8_lossy(&output.stdout).trim_end())
}

#[test]
fn the_short_name_of_a_theme_file_is_refused_and_nothing_opens() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-short-name-")
        .tempdir()
        .unwrap();
    let long = temp.path().join("a long name.theme");
    std::fs::write(&long, "text\n").unwrap();
    let short = short_name(&long);
    let cut = short
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("the"));
    if !cut {
        println!(
            "skipped: the volume gives no short name for {} (got {})",
            long.display(),
            short.display()
        );
        return;
    }

    let called = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&called);
    let mut session = Session::new();
    session
        .state_mut::<Opener>()
        .expect("the opener slot")
        .install_shell(move |path| {
            record.lock().unwrap().push(path.to_path_buf());
            Ok(())
        });
    let outcome = session.dispatch(
        "user.open_with",
        json!({"path": short.display().to_string()}),
    );
    let error = outcome.expect_err("the short name of a theme was opened");
    assert_eq!(error.code(), 1003, "{error:?}");
    assert_eq!(error.kind(), "open_with.executable");
    assert_eq!(*called.lock().unwrap(), Vec::<PathBuf>::new());
}
