//! A clipboard command is started, not awaited: the call returns at once,
//! a thread feeds and reaps the program.

#![cfg(unix)]

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pathlamp_platform::clipboard::{CommandError, run_command};

const GUARD: Duration = Duration::from_secs(10);
/// The most a call may take: far above a spawn, far below the 2 s the
/// slow programs here run.
const PROMPT: Duration = Duration::from_millis(500);

/// Writing a script while another test forks leaves the file open in the
/// child for a moment, and running it then fails with "text file busy":
/// the tests run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

struct Dir(
    PathBuf,
    #[allow(dead_code)] tempfile::TempDir,
    #[allow(dead_code)] MutexGuard<'static, ()>,
);

impl Dir {
    fn new(name: &str) -> Dir {
        let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let handle = tempfile::Builder::new()
            .prefix(&format!("cl-spawn-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        Dir(dir, handle, guard)
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let give_up = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn a_program_that_runs_for_two_seconds_does_not_hold_the_call_for_500_ms() {
    // A busy machine can make any one run slow: the fastest of some counts.
    let attempt = || {
        let dir = Dir::new("slow");
        let script = dir.script("slow", "exec sleep 2");
        let started = Instant::now();
        run_command(&script.display().to_string(), "x", GUARD, &[]).unwrap();
        let took = started.elapsed();
        [took]
    };
    in_turns(1, attempt, |&[took]| took < PROMPT).unwrap_or_else(|[took]| panic!("{took:?}"));
}

#[test]
fn the_program_still_gets_the_whole_text_on_stdin() {
    let dir = Dir::new("text");
    let script = dir.script("sink", "cat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"");
    let out = dir.0.join("out");
    let text = "0123456789\n".repeat(7_000);
    run_command(
        &format!("{} {}", script.display(), out.display()),
        &text,
        GUARD,
        &[],
    )
    .unwrap();
    wait_until("the program's file", || {
        fs::read_to_string(&out).is_ok_and(|got| got == text)
    });
}

#[test]
fn a_program_that_never_reads_stdin_is_killed_by_the_leak_guard() {
    // A busy machine can make any one run slow: the fastest of some counts.
    let attempt = || {
        let dir = Dir::new("leak");
        let pid_file = dir.0.join("pid");
        let script = dir.script("stuck", "echo $$ > \"$1\"; exec sleep 30");
        let text = "z".repeat(70_000);
        let started = Instant::now();
        run_command(
            &format!("{} {}", script.display(), pid_file.display()),
            &text,
            Duration::from_millis(300),
            &[],
        )
        .unwrap();
        let took = started.elapsed();
        wait_until("the program's pid", || {
            fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))
        });
        let pid = fs::read_to_string(&pid_file).unwrap().trim().to_owned();
        wait_until("the leak guard to kill it", || !alive(&pid));
        [took]
    };
    in_turns(1, attempt, |&[took]| took < PROMPT).unwrap_or_else(|[took]| panic!("{took:?}"));
}

#[test]
fn a_program_that_exits_at_once_leaves_no_zombie() {
    let dir = Dir::new("reap");
    let pid_file = dir.0.join("pid");
    let script = dir.script("quick", "echo $$ > \"$1\"");
    run_command(
        &format!("{} {}", script.display(), pid_file.display()),
        "x",
        GUARD,
        &[],
    )
    .unwrap();
    wait_until("the program's pid", || {
        fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))
    });
    let pid = fs::read_to_string(&pid_file).unwrap().trim().to_owned();
    // A reaped process is gone; an unreaped one stays as a zombie, which
    // `kill -0` still finds.
    wait_until("the program to be reaped", || !alive(&pid));
}

#[test]
fn a_missing_program_is_still_a_spawn_error_at_once() {
    // A busy machine can make any one run slow: the fastest of some counts.
    let attempt = || {
        // It forks too, so it waits its turn like the tests with a script.
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let started = Instant::now();
        let result = run_command("/no/such/clipboard-program", "x", GUARD, &[]);
        assert!(
            matches!(result, Err(CommandError::Spawn { .. })),
            "{result:?}"
        );
        let took = started.elapsed();
        [took]
    };
    in_turns(1, attempt, |&[took]| took < PROMPT).unwrap_or_else(|[took]| panic!("{took:?}"));
}
