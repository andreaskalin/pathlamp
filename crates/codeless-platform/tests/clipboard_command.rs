//! Running a clipboard command: text on stdin, no shell, bounded.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use codeless_platform::clipboard::{CommandError, run_command};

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
    let script = dir.script("sink", "cat > \"$1\"");
    let out = dir.path("out");
    let text = "a \"quoted\" $(touch pwned); `x` \\ line\nsecond\u{e9}\x1b[2J\n";
    run_command(&line(&script, &[&out]), text, LONG).unwrap();
    assert_eq!(fs::read_to_string(&out).unwrap(), text);
    assert!(!Path::new("pwned").exists());
}

#[test]
fn seventy_kilobytes_arrive_whole() {
    let dir = Dir::new("big");
    let script = dir.script("sink", "cat > \"$1\"");
    let out = dir.path("out");
    let text = "0123456789".repeat(7_000);
    run_command(&line(&script, &[&out]), &text, LONG).unwrap();
    assert_eq!(fs::read_to_string(&out).unwrap(), text);
}

#[test]
fn arguments_split_on_whitespace_and_there_is_no_shell() {
    let dir = Dir::new("args");
    let script = dir.script("args", "printf '%s|' \"$@\" > \"$1\"");
    let out = dir.path("out");
    run_command(
        &format!("{} {} a  $HOME *", script.display(), out.display()),
        "",
        LONG,
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(&out).unwrap(),
        format!("{}|a|$HOME|*|", out.display())
    );
}

#[test]
fn a_failing_command_reports_its_exit_status_and_stderr() {
    let dir = Dir::new("fail");
    let script = dir.script("fail", "echo no display >&2; exit 3");
    match run_command(&script.display().to_string(), "x", LONG) {
        Err(CommandError::Failed {
            status,
            stderr,
            program,
        }) => {
            assert_eq!(status, Some(3));
            assert!(stderr.contains("no display"), "{stderr:?}");
            assert!(program.ends_with("fail"), "{program}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_command_ended_by_a_signal_has_no_status() {
    let dir = Dir::new("sig");
    let script = dir.script("sig", "kill -9 $$");
    assert!(matches!(
        run_command(&script.display().to_string(), "x", LONG),
        Err(CommandError::Failed { status: None, .. })
    ));
}

#[test]
fn a_missing_program_is_a_spawn_error() {
    assert!(matches!(
        run_command("/no/such/clipboard-program", "x", LONG),
        Err(CommandError::Spawn { .. })
    ));
}

#[test]
fn an_empty_command_line_is_refused() {
    assert!(matches!(
        run_command("", "x", LONG),
        Err(CommandError::Empty)
    ));
    assert!(matches!(
        run_command("  \t ", "x", LONG),
        Err(CommandError::Empty)
    ));
}

#[test]
fn a_command_that_ignores_stdin_still_succeeds() {
    let dir = Dir::new("ignore");
    let script = dir.script("ignore", "exit 0");
    let text = "z".repeat(70_000);
    run_command(&script.display().to_string(), &text, LONG).unwrap();
}

#[test]
fn a_command_that_outlives_the_timeout_is_killed() {
    let dir = Dir::new("hang");
    let script = dir.script("hang", "exec sleep 30");
    let started = Instant::now();
    let result = run_command(
        &script.display().to_string(),
        "x",
        Duration::from_millis(150),
    );
    assert!(
        matches!(result, Err(CommandError::TimedOut { .. })),
        "{result:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(5));
}
