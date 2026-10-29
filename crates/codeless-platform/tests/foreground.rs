//! What a program that holds the terminal needs of the platform: the
//! interrupt keys ignored in codeless meanwhile and given back to the
//! program, the program in codeless's own process group and killed by
//! its process id alone, and a wait for input that a reader can stop
//! between.
//!
//! The tests that change this process's signal dispositions take one
//! lock, so that one test's restore never undoes another's change.

#![cfg(unix)]

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use codeless_platform::signals::{Signal, ignore_interrupts, listen, send};
use codeless_platform::spawn::{Input, Output, RunSpec, run};
use codeless_platform::tty::wait_readable;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Held while a test changes this process's signal dispositions.
static SIGNALS: Mutex<()> = Mutex::new(());

fn signals() -> std::sync::MutexGuard<'static, ()> {
    SIGNALS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A directory of its own, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-fg-{}-{name}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `program` in codeless's group, its stdout captured.
fn in_our_group(program: &Path) -> RunSpec {
    RunSpec {
        program: program.to_path_buf(),
        args: Vec::new(),
        env: Vec::new(),
        stdin: Input::Closed,
        stdout: Output::Capture,
        stderr: Output::Capture,
        limit: 1 << 20,
        own_group: false,
    }
}

#[test]
fn while_interrupts_are_ignored_sigint_and_sigquit_do_not_end_this_process_and_after_they_are_handled_again()
 {
    let _held = signals();
    let mut listener = listen(&[Signal::Int]).unwrap();
    let ignored = ignore_interrupts().unwrap();
    // A signal sent to this process is delivered before `kill` returns;
    // were either not ignored, its default action would end the test.
    send(std::process::id(), Signal::Int).unwrap();
    // SAFETY: kill(2) has no memory-safety preconditions.
    assert_eq!(
        unsafe { libc::kill(libc::getpid(), libc::SIGQUIT) },
        0,
        "SIGQUIT sent"
    );
    drop(ignored);
    // The listener's handler is back: the next SIGINT reaches it.
    send(std::process::id(), Signal::Int).unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(listener.next());
    });
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), Some(Signal::Int));
}

#[test]
fn a_program_in_our_group_gets_the_default_interrupt_action_while_we_ignore_it() {
    let _held = signals();
    let dir = Dir::new("default");
    let program = dir.script("p", "kill -INT $$\nexit 0");
    let ignored = ignore_interrupts().unwrap();
    let finished = run(in_our_group(&program)).unwrap().wait().unwrap();
    drop(ignored);
    assert_eq!(finished.signal, Some(libc::SIGINT), "{finished:?}");
}

#[test]
fn a_program_not_given_its_own_group_is_in_codeless_s_group() {
    let dir = Dir::new("group");
    let program = dir.script("p", "ps -o pgid= -p $$");
    let mut running = run(in_our_group(&program)).unwrap();
    assert_eq!(running.group(), None, "it leads no group of its own");
    assert!(running.wait_timeout(TIMEOUT).unwrap());
    let finished = running.wait().unwrap();
    let group: i32 = String::from_utf8_lossy(&finished.stdout.bytes)
        .trim()
        .parse()
        .unwrap();
    // SAFETY: getpgrp has no preconditions.
    assert_eq!(group, unsafe { libc::getpgrp() });
}

#[test]
fn kill_ends_a_program_that_ends_when_asked() {
    let dir = Dir::new("kill");
    let program = dir.script("p", "exec sleep 30");
    let mut running = run(in_our_group(&program)).unwrap();
    let started = Instant::now();
    running.kill(Duration::from_secs(5)).unwrap();
    assert!(running.wait_timeout(Duration::ZERO).unwrap(), "it is gone");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "asked, not made"
    );
    assert_eq!(running.wait().unwrap().signal, Some(libc::SIGTERM));
}

#[test]
fn kill_insists_on_a_program_that_ignores_the_request() {
    let dir = Dir::new("insist");
    let program = dir.script("p", "trap '' TERM\nexec sleep 30");
    let mut running = run(in_our_group(&program)).unwrap();
    // The trap is set before the first request can come.
    std::thread::sleep(Duration::from_millis(200));
    running.kill(Duration::from_millis(100)).unwrap();
    assert!(running.wait_timeout(Duration::ZERO).unwrap(), "it is gone");
    assert_eq!(running.wait().unwrap().signal, Some(libc::SIGKILL));
}

#[test]
fn killing_a_program_that_has_ended_is_not_an_error() {
    let dir = Dir::new("ended");
    let program = dir.script("p", "exit 4");
    let mut running = run(in_our_group(&program)).unwrap();
    assert!(running.wait_timeout(TIMEOUT).unwrap());
    running.kill(Duration::from_millis(100)).unwrap();
    assert_eq!(running.wait().unwrap().code, Some(4));
}

/// A pipe as two files: what is written to the second can be read from
/// the first.
fn pipe() -> (File, File) {
    let (reader, writer) = std::io::pipe().unwrap();
    (
        File::from(std::os::fd::OwnedFd::from(reader)),
        File::from(std::os::fd::OwnedFd::from(writer)),
    )
}

#[test]
fn wait_readable_times_out_on_nothing_and_returns_at_once_on_something() {
    let (reader, mut writer) = pipe();
    let started = Instant::now();
    assert!(!wait_readable(&reader, Duration::from_millis(50)).unwrap());
    assert!(started.elapsed() >= Duration::from_millis(50));
    writer.write_all(b"x").unwrap();
    assert!(wait_readable(&reader, TIMEOUT).unwrap());
}

#[test]
fn wait_readable_returns_at_the_end_of_the_input() {
    let (reader, writer) = pipe();
    drop(writer);
    assert!(wait_readable(&reader, TIMEOUT).unwrap());
}
