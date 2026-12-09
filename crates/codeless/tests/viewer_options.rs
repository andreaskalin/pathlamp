//! The viewer's own options, as a black box. `--session`, `--no-socket` and
//! FILE belong to the viewer: before a subcommand they are a usage error
//! (status 2, nothing runs). The assignment flags (`--keys`, `--mouse`, the
//! `-N`-style flags) are global and accepted before or after a subcommand.
//! The viewer forms still work. The user's real configuration is never read:
//! HOME and XDG_CONFIG_HOME point into a scratch directory.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn scratch(name: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("codeless-viewopts-{name}-"))
        .tempdir()
        .unwrap();
    fs::create_dir_all(dir.path().join("xdg/codeless")).unwrap();
    fs::write(dir.path().join("doc.md"), "# Title\n\nSome text.\n").unwrap();
    dir
}

/// `codeless ARGS`, in `dir`, with a clean environment and no stdin. A
/// run that is still going after a while is killed and fails the test, so
/// a viewer-only option that is wrongly accepted cannot hang the suite.
fn codeless(dir: &Path, args: &[&str]) -> Output {
    let mut child = common::codeless()
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("{args:?} did not exit within 20 seconds");
        }
        thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

/// The refusal of a viewer-only option before a subcommand: status 2,
/// nothing on standard output, a message on standard error.
fn assert_refused(dir: &Path, args: &[&str], message: &str) {
    let output = codeless(dir, args);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(output.stdout.is_empty(), "{args:?} printed: {output:?}");
    assert!(stderr.contains(message), "{args:?}: {stderr}");
}

/// The value of the option `name` for `codeless ARGS... run config.get`.
fn option_value(dir: &Path, flags: &[&str], name: &str) -> Value {
    let mut args = flags.to_vec();
    let name = format!("name={name}");
    args.extend(["run", "config.get", &name]);
    let output = codeless(dir, &args);
    assert_eq!(output.status.code(), Some(0), "{flags:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn session_before_a_subcommand_is_refused() {
    let tmp = scratch("session");
    let dir = tmp.path();
    assert_refused(
        dir,
        &["--session", "x", "ctl", "session.info"],
        "--session applies to the viewer only",
    );
    let output = codeless(dir, &["--session", "x", "ctl", "session.info"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(stderr.contains("codeless ctl --session x"), "{stderr}");
}

#[test]
fn no_socket_before_a_subcommand_is_refused() {
    let tmp = scratch("no-socket");
    let dir = tmp.path();
    assert_refused(
        dir,
        &["--no-socket", "run", "doc.info"],
        "--no-socket applies to the viewer only",
    );
}

#[test]
fn file_before_a_subcommand_is_refused() {
    let tmp = scratch("file");
    let dir = tmp.path();
    assert_refused(
        dir,
        &["doc.md", "run", "config.list"],
        "FILE applies to the viewer only",
    );
    assert_refused(
        dir,
        &["doc.md", "render"],
        "FILE applies to the viewer only",
    );
}

#[test]
fn keys_and_mouse_are_assignments_accepted_before_a_subcommand() {
    let tmp = scratch("assignments");
    let dir = tmp.path();
    assert_eq!(
        option_value(dir, &["--keys", "less"], "keys.profile"),
        json!("less")
    );
    assert_eq!(
        option_value(dir, &["--mouse", "never"], "term.mouse"),
        json!("never")
    );
    let output = codeless(dir, &["--keys", "vi", "render", "doc.md"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!output.stdout.is_empty(), "{output:?}");
}

#[test]
fn global_options_are_still_accepted_before_a_subcommand() {
    let tmp = scratch("globals");
    let dir = tmp.path();
    assert_eq!(
        option_value(
            dir,
            &["--set", "view.line_numbers=true"],
            "view.line_numbers"
        ),
        json!(true)
    );
    assert_eq!(option_value(dir, &["-N"], "view.line_numbers"), json!(true));
    let output = codeless(dir, &["--color", "never", "render", "doc.md"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!output.stdout.is_empty(), "{output:?}");
}

#[test]
fn viewer_forms_still_render_a_file() {
    let tmp = scratch("viewer");
    let dir = tmp.path();
    for args in [
        vec!["--session", "x", "doc.md"],
        vec!["--no-socket", "doc.md"],
        vec!["--keys", "less", "doc.md"],
    ] {
        let output = codeless(dir, &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert!(!output.stdout.is_empty(), "{args:?}: {output:?}");
    }
}

#[test]
fn the_help_says_session_names_the_viewer_and_ctl_chooses_one() {
    let tmp = scratch("help");
    let dir = tmp.path();
    let output = codeless(dir, &["--help"]);
    let help = String::from_utf8_lossy(&output.stdout).into_owned();
    let flat = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("viewer's own session"), "{help}");
    assert!(flat.contains("ctl --session"), "{help}");
}
