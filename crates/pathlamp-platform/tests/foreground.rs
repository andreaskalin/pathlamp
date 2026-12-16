//! What a program that holds the terminal needs of the platform: the
//! interrupt keys ignored in pathlamp meanwhile and given back to the
//! program, the program in pathlamp's own process group and killed by
//! its process id alone, and a wait for input that a reader can stop
//! between.
//!
//! The tests that change this process's signal dispositions take one
//! lock, so that one test's restore never undoes another's change.

#![cfg(unix)]

use std::fs::{self, File};
use std::io::Write;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{Signal, ignore_interrupts, listen, send};
use pathlamp_platform::spawn::{Input, Output, RunSpec, run};
use pathlamp_platform::tty::wait_readable;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Held while a test changes this process's signal dispositions.
static SIGNALS: Mutex<()> = Mutex::new(());

fn signals() -> std::sync::MutexGuard<'static, ()> {
    SIGNALS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A directory of its own, removed when dropped.
struct Dir(PathBuf, #[allow(dead_code)] tempfile::TempDir);

impl Dir {
    fn new(name: &str) -> Dir {
        let handle = tempfile::Builder::new()
            .prefix(&format!("cl-fg-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        Dir(dir, handle)
    }

    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

/// `program` in pathlamp's group, its stdout captured.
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
fn a_program_not_given_its_own_group_is_in_pathlamp_s_group() {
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

/// A terminal, where macOS's `poll` reports every descriptor ready at
/// once: nothing typed is nothing to read, a typed line is something.
#[test]
fn wait_readable_times_out_on_a_terminal_with_nothing_typed_and_returns_on_a_line() {
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: openpty writes the two descriptors through the pointers;
    // no name, settings or size are passed.
    let opened = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(opened, 0, "{}", std::io::Error::last_os_error());
    // SAFETY: openpty succeeded, so both are open descriptors that
    // nothing else owns.
    let (mut master, terminal) = unsafe {
        (
            File::from(OwnedFd::from_raw_fd(master)),
            File::from(OwnedFd::from_raw_fd(slave)),
        )
    };
    let started = Instant::now();
    assert!(!wait_readable(&terminal, Duration::from_millis(50)).unwrap());
    assert!(started.elapsed() >= Duration::from_millis(50));
    // The terminal is in canonical mode: a line is readable once ended.
    master.write_all(b"x\n").unwrap();
    assert!(wait_readable(&terminal, TIMEOUT).unwrap());
}

/// A descriptor numbered above `FD_SETSIZE` (1024), which `select`
/// cannot wait for: a process with many files open still has to wait
/// for its terminal. Not on macOS, where `select` stays (its `poll`
/// cannot wait on a terminal) with its limit.
#[cfg(not(target_os = "macos"))]
#[test]
fn wait_readable_works_on_a_terminal_descriptor_numbered_above_1024() {
    use std::os::fd::AsRawFd;
    const HIGH: libc::c_int = 1100;
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes the struct behind the pointer.
    assert_eq!(
        unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) },
        0,
        "{}",
        std::io::Error::last_os_error()
    );
    if limit.rlim_max <= HIGH as libc::rlim_t {
        eprintln!(
            "skipped: the hard limit on open files is {}, not above {HIGH}",
            limit.rlim_max
        );
        return;
    }
    if limit.rlim_cur <= HIGH as libc::rlim_t {
        limit.rlim_cur = limit.rlim_max;
        // SAFETY: setrlimit reads the struct behind the pointer.
        assert_eq!(
            unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) },
            0,
            "{}",
            std::io::Error::last_os_error()
        );
    }
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: openpty writes the two descriptors through the pointers;
    // no name, settings or size are passed.
    let opened = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(opened, 0, "{}", std::io::Error::last_os_error());
    // SAFETY: openpty succeeded, so both are open descriptors that
    // nothing else owns.
    let (mut master, low) = unsafe {
        (
            File::from(OwnedFd::from_raw_fd(master)),
            OwnedFd::from_raw_fd(slave),
        )
    };
    // SAFETY: fcntl with F_DUPFD on an open descriptor.
    let high = unsafe { libc::fcntl(low.as_raw_fd(), libc::F_DUPFD, HIGH) };
    assert!(high >= HIGH, "{}", std::io::Error::last_os_error());
    // SAFETY: fcntl returned a new descriptor that nothing else owns.
    let terminal = File::from(unsafe { OwnedFd::from_raw_fd(high) });
    let started = Instant::now();
    assert!(!wait_readable(&terminal, Duration::from_millis(50)).unwrap());
    assert!(started.elapsed() >= Duration::from_millis(50));
    master.write_all(b"x\n").unwrap();
    assert!(wait_readable(&terminal, TIMEOUT).unwrap());
}

#[test]
fn wait_readable_returns_at_the_end_of_the_input() {
    let (reader, writer) = pipe();
    drop(writer);
    assert!(wait_readable(&reader, TIMEOUT).unwrap());
}
