//! Starting a clipboard command: text on stdin, no shell. The command
//! runs on its own, so the tests wait for what it writes.

#![cfg(unix)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use codeless_platform::clipboard::{CommandError, run_command};

/// Waits for the file `path` to hold exactly `want`, written whole by
/// the program (it writes aside and renames).
fn wait_for(path: &Path, want: &str) {
    let give_up = Instant::now() + Duration::from_secs(10);
    while fs::read_to_string(path).ok().as_deref() != Some(want) {
        assert!(
            Instant::now() < give_up,
            "{} never held the text",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

const LONG: Duration = Duration::from_secs(10);

/// Writing a script while another test forks leaves the file open in the
/// child for a moment, and running it then fails with "text file busy":
/// the tests run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

struct Dir(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

impl Dir {
    fn new(name: &str) -> Dir {
        let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cl-cmd-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir, guard)
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn line(script: &Path, args: &[&Path]) -> String {
    let mut line = script.display().to_string();
    for arg in args {
        line.push(' ');
        line.push_str(&arg.display().to_string());
    }
    line
}

#[test]
fn the_text_arrives_on_stdin_exactly() {
    let dir = Dir::new("stdin");
    let script = dir.script("sink", "cat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"");
    let out = dir.path("out");
    let text = "a \"quoted\" $(touch pwned); `x` \\ line\nsecond\u{e9}\x1b[2J\n";
    run_command(&line(&script, &[&out]), text, LONG, &[]).unwrap();
    wait_for(&out, text);
    assert!(!Path::new("pwned").exists());
}

#[test]
fn seventy_kilobytes_arrive_whole() {
    let dir = Dir::new("big");
    let script = dir.script("sink", "cat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"");
    let out = dir.path("out");
    let text = "0123456789".repeat(7_000);
    run_command(&line(&script, &[&out]), &text, LONG, &[]).unwrap();
    wait_for(&out, &text);
}

#[test]
fn arguments_split_on_whitespace_and_there_is_no_shell() {
    let dir = Dir::new("args");
    let script = dir.script(
        "args",
        "printf '%s|' \"$@\" > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"",
    );
    let out = dir.path("out");
    run_command(
        &format!("{} {} a  $HOME *", script.display(), out.display()),
        "",
        LONG,
        &[],
    )
    .unwrap();
    wait_for(&out, &format!("{}|a|$HOME|*|", out.display()));
}

#[test]
fn a_missing_program_is_a_spawn_error() {
    // It forks too, so it waits its turn like the tests with a script.
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    assert!(matches!(
        run_command("/no/such/clipboard-program", "x", LONG, &[]),
        Err(CommandError::Spawn { .. })
    ));
}

#[test]
fn an_empty_command_line_is_refused() {
    assert!(matches!(
        run_command("", "x", LONG, &[]),
        Err(CommandError::Empty)
    ));
    assert!(matches!(
        run_command("  \t ", "x", LONG, &[]),
        Err(CommandError::Empty)
    ));
}

#[test]
fn a_command_that_ignores_stdin_still_succeeds() {
    let dir = Dir::new("ignore");
    let script = dir.script("ignore", "exit 0");
    let text = "z".repeat(70_000);
    run_command(&script.display().to_string(), &text, LONG, &[]).unwrap();
}

#[test]
fn the_environment_given_reaches_the_command_set_and_removed() {
    let dir = Dir::new("env");
    let script = dir.script(
        "env",
        "cat > /dev/null; printf '%s|%s' \"${CL_CLIP_SET-unset}\" \"${HOME-unset}\" > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"",
    );
    let out = dir.path("out");
    let env = [
        (OsString::from("CL_CLIP_SET"), Some(OsString::from("a b"))),
        (OsString::from("HOME"), None),
    ];
    run_command(&line(&script, &[&out]), "x", LONG, &env).unwrap();
    wait_for(&out, "a b|unset");
}
