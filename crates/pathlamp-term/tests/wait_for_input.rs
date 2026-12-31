//! What a reader makes of a wait for the terminal that fails: one that a
//! signal broke off is begun again, any other failure is told. The
//! `pathlamp-term-fixture` binary reads; Linux only, where a thread can be
//! found and sent a signal, and the wait of a running process be made to
//! fail.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{self, Signal};
use pathlamp_ptytest::{Harness, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The fixture reading keys, and its process.
fn reading() -> (Harness, u32) {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(fixture, &["pid", "keys"], SIZE, options).unwrap();
    let screen = wait_for(&harness, "ready");
    let pid = screen.rows().iter().find_map(|r| r.strip_prefix("pid "));
    let pid = pid.unwrap().trim().parse().unwrap();
    (harness, pid)
}

#[track_caller]
fn wait_for(harness: &Harness, text: &str) -> Screen {
    let failed = |screen: &Screen| screen.contains("pathlamp-term-fixture:");
    let screen = harness
        .wait_for(|s| s.contains(text) || failed(s), TIMEOUT)
        .unwrap_or_else(|error| panic!("no `{text}`: {error}"));
    assert!(screen.contains(text), "no `{text}`; screen:\n{screen}");
    screen
}

/// The thread of `pid` that reads the terminal, once it has taken its name;
/// the system keeps 15 bytes of it.
fn input_thread(pid: u32) -> u32 {
    let named = |task: &std::fs::DirEntry| {
        let name = std::fs::read_to_string(task.path().join("comm")).unwrap_or_default();
        name.trim_end() == "pathlamp-term-i"
    };
    let limit = Instant::now() + TIMEOUT;
    loop {
        let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).unwrap();
        if let Some(task) = tasks.flatten().find(named) {
            return task.file_name().to_str().unwrap().parse().unwrap();
        }
        assert!(Instant::now() < limit, "no input thread");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A resize, say: its signal may come to the thread that waits.
#[test]
fn a_wait_that_a_signal_breaks_off_is_begun_again() {
    let (harness, pid) = reading();
    let thread = input_thread(pid);
    for (before, key) in ['a', 'b', 'c', 'd', 'e'].into_iter().enumerate() {
        // Sent to a thread's number, the system hands it to that thread.
        signals::send(thread, Signal::Winch).unwrap();
        // Told only once the signal was handled. A key sent sooner could end
        // the wait before the signal does.
        let told = |s: &Screen| s.to_string().matches("resize ").count() > before;
        harness.wait_for(told, TIMEOUT).unwrap();
        harness.send_keys(&key.to_string()).unwrap();
        wait_for(&harness, &format!("key Char('{key}')"));
    }
}

/// With no file allowed any more, Linux refuses to wait for even one.
#[test]
fn a_wait_that_fails_is_told_and_not_tried_for_ever() {
    let (harness, pid) = reading();
    let limit = ["--pid", &pid.to_string(), "--nofile=0:0"].map(str::to_owned);
    assert!(
        Command::new("prlimit")
            .args(limit)
            .status()
            .unwrap()
            .success()
    );
    // Not `wait_for`, which may look before the whole line is there.
    let told = |s: &Screen| s.contains("Invalid argument");
    harness.wait_for(told, TIMEOUT).unwrap();
}
