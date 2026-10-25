//! The viewer's own options, as a black box. A viewer-only option before a
//! subcommand is a usage error (status 2, nothing runs); a global option
//! stays accepted there; the viewer forms still work. The user's real
//! configuration is never read: HOME and XDG_CONFIG_HOME point into a
//! scratch directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codeless-viewopts-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("xdg/codeless")).unwrap();
    fs::write(dir.join("doc.md"), "# Title\n\nSome text.\n").unwrap();
    dir
}

/// `codeless ARGS`, in `dir`, with a clean environment and no stdin. A
/// run that is still going after a while is killed and fails the test, so
/// a viewer-only option that is wrongly accepted cannot hang the suite.
fn codeless(dir: &Path, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_codeless"))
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
fn assert_refused(dir: &Path, args: &[&str]) {
    let output = codeless(dir, args);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
    assert!(output.stdout.is_empty(), "{args:?} printed: {output:?}");
    assert!(stderr.contains("applies to the viewer only"), "{args:?}: {stderr}");
}

/// The value of the option `name` for `codeless ARGS... run config.get`.
fn option_value(dir: &Path, flags: &[&str], name: &str) -> String {
    let mut args = flags.to_vec();
    let name = format!("name={name}");
    args.extend(["run", "config.get", &name]);
    let output = codeless(dir, &args);
    assert_eq!(output.status.code(), Some(0), "{flags:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn session_before_a_subcommand_is_refused() {
    let dir = scratch("session");
    assert_refused(&dir, &["--session", "x", "ctl", "session.info"]);
    let output = codeless(&dir, &["--session", "x", "ctl", "session.info"]);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(stderr.contains("codeless ctl --session x"), "{stderr}");
}

#[test]
fn no_socket_before_a_subcommand_is_refused() {
    let dir = scratch("no-socket");
    assert_refused(&dir, &["--no-socket", "run", "doc.info"]);
}

#[test]
fn keys_before_a_subcommand_is_refused() {
    let dir = scratch("keys");
    assert_refused(&dir, &["--keys", "vi", "render", "doc.md"]);
}

#[test]
fn mouse_before_a_subcommand_is_refused() {
    let dir = scratch("mouse");
    assert_refused(&dir, &["--mouse", "never", "serve", "--headless", "--size", "80x24"]);
}

#[test]
fn global_options_are_still_accepted_before_a_subcommand() {
    let dir = scratch("globals");
    assert_eq!(
        option_value(&dir, &["--set", "view.line_numbers=true"], "view.line_numbers"),
        "true"
    );
    assert_eq!(option_value(&dir, &["-N"], "view.line_numbers"), "true");
    let output = codeless(&dir, &["--color", "never", "render", "doc.md"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!output.stdout.is_empty(), "{output:?}");
}

#[test]
fn viewer_forms_still_render_a_file() {
    let dir = scratch("viewer");
    for args in [
        vec!["--session", "x", "doc.md"],
        vec!["--no-socket", "doc.md"],
        vec!["--keys", "less", "doc.md"],
    ] {
        let output = codeless(&dir, &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert!(!output.stdout.is_empty(), "{args:?}: {output:?}");
    }
}

#[test]
fn the_help_says_session_names_the_viewer_and_ctl_chooses_one() {
    let dir = scratch("help");
    let output = codeless(&dir, &["--help"]);
    let help = String::from_utf8_lossy(&output.stdout).into_owned();
    let flat = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("viewer's own session"), "{help}");
    assert!(flat.contains("ctl --session"), "{help}");
}
