//! `signals::before_an_end_by`: some last work before a signal ends the
//! process. The process is this test binary, started again.

#![cfg(unix)]

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{Signal, before_an_end_by, send, wait_for_an_end};

/// Set for [`waits_for_a_signal`].
const STARTED: &str = "PATHLAMP_TEST_BEFORE_AN_END";

/// Not a test: the process that the tests end.
#[test]
#[ignore = "a program that the other tests start"]
fn waits_for_a_signal() {
    if std::env::var_os(STARTED).is_none() {
        return;
    }
    // Not `println`, which the test harness captures.
    let say = |word: &str| {
        use std::io::Write;
        writeln!(std::io::stderr(), "{word}").unwrap();
    };
    before_an_end_by(&[Signal::Int, Signal::Term, Signal::Hup], move || {
        std::thread::sleep(Duration::from_millis(100));
        say("work");
    })
    .unwrap();
    say("ready");
    std::thread::sleep(Duration::from_secs(20));
    say("not ended");
}

/// Starts the process with the signals `ignored` ignored, sends it `signals`
/// and returns the signal that ended it and what it said after `ready`.
fn ended_by(ignored: &str, signals: &[Signal]) -> (Option<i32>, String) {
    ended_with_pauses_by(ignored, signals, Duration::from_millis(300))
}

/// The signal that ended the process, which got `signals` without a pause.
fn ended_at_once_by(signals: &[Signal]) -> Option<i32> {
    ended_with_pauses_by("", signals, Duration::ZERO).0
}

fn ended_with_pauses_by(
    ignored: &str,
    signals: &[Signal],
    pause: Duration,
) -> (Option<i32>, String) {
    let trap = format!("{ignored}exec \"$0\" --exact waits_for_a_signal --ignored --quiet");
    let mut child = Command::new("/bin/sh")
        .args(["-c", &trap])
        .arg(std::env::current_exe().unwrap())
        .env(STARTED, "1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = BufReader::new(child.stderr.take().unwrap());
    let mut line = String::new();
    while line != "ready\n" {
        line.clear();
        assert_ne!(said.read_line(&mut line).unwrap(), 0, "never ready");
    }
    for signal in signals {
        send(child.id(), *signal).unwrap();
        std::thread::sleep(pause);
    }
    let mut rest = String::new();
    said.read_to_string(&mut rest).unwrap();
    (child.wait().unwrap().signal(), rest)
}

#[test]
fn the_work_is_done_and_the_process_ends_by_the_signal() {
    for signal in [Signal::Int, Signal::Term, Signal::Hup] {
        let expected = Some(signal.exit_status() - 128);
        assert_eq!(ended_by("", &[signal]), (expected, "work\n".to_owned()));
    }
}

#[test]
fn a_signal_that_is_ignored_from_the_start_stays_ignored() {
    let ended = ended_by(
        "trap '' HUP INT; ",
        &[Signal::Hup, Signal::Int, Signal::Term],
    );
    let term = Some(Signal::Term.exit_status() - 128);
    assert_eq!(ended, (term, "work\n".to_owned()));
}

/// Of two signals close together the first is the one, as without
/// `before_an_end_by`. The system may hand both to the process at the same
/// time, to a thread each, so that this holds of most tries only.
#[test]
fn of_two_signals_the_first_ends_the_process() {
    for second in [Signal::Int, Signal::Hup] {
        let tries: Vec<_> = (0..12)
            .map(|_| ended_at_once_by(&[Signal::Term, second]))
            .collect();
        let term = Some(Signal::Term.exit_status() - 128);
        let by_the_first = tries.iter().filter(|&&by| by == term).count();
        assert!(by_the_first > 8, "{second:?} after Term: {tries:?}");
    }
}

/// How long the work of [`comes_to_its_own_end`] takes, in milliseconds, or
/// `panic`.
const WORK: &str = "PATHLAMP_TEST_LAST_WORK";

/// The status with which [`comes_to_its_own_end`] ends by itself.
const OWN: i32 = 7;

/// Not a test: a process that ends by itself when its input does.
#[test]
#[ignore = "a program that the other tests start"]
fn comes_to_its_own_end() {
    let Ok(work) = std::env::var(WORK) else {
        return;
    };
    let work = move || match work.parse() {
        Ok(work) => std::thread::sleep(Duration::from_millis(work)),
        Err(_) => panic!("the last work panics"),
    };
    before_an_end_by(&[Signal::Int], work).unwrap();
    eprintln!("ready");
    std::io::stdin().read_to_end(&mut Vec::new()).unwrap();
    wait_for_an_end();
    std::process::exit(OWN);
}

/// Has a process whose last work takes `work` come to its own end, after
/// SIGINT if `interrupted`: how it ended, and how long that took.
fn own_end(work: &str, interrupted: bool) -> (ExitStatus, Duration) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "comes_to_its_own_end",
            "--ignored",
            "--nocapture",
        ])
        .env(WORK, work)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = BufReader::new(child.stderr.take().unwrap());
    let mut line = String::new();
    while line != "ready\n" {
        line.clear();
        assert_ne!(said.read_line(&mut line).unwrap(), 0, "never ready");
    }
    if interrupted {
        send(child.id(), Signal::Int).unwrap();
        // Time for the signal to be heard; the work takes longer.
        std::thread::sleep(Duration::from_millis(200));
    }
    let started = Instant::now();
    drop(child.stdin.take());
    (child.wait().unwrap(), started.elapsed())
}

#[test]
fn a_process_that_has_heard_a_signal_ends_by_it_and_not_by_itself() {
    let (status, _) = own_end("1000", true);
    let expected = Some(Signal::Int.exit_status() - 128);
    assert_eq!(status.signal(), expected, "{status:?}");
}

#[test]
fn a_process_that_has_heard_no_signal_ends_at_once_with_its_own_status() {
    let (status, took) = own_end("1000", false);
    assert_eq!(status.code(), Some(OWN), "{status:?}");
    assert!(took < Duration::from_secs(2), "it waited: {took:?}");
}

#[test]
fn work_that_panics_does_not_keep_the_signal_from_ending_the_process() {
    let (status, _) = own_end("panic", true);
    let expected = Some(Signal::Int.exit_status() - 128);
    assert_eq!(status.signal(), expected, "{status:?}");
}

/// Work that never ends does not keep the process.
#[test]
fn the_wait_for_the_end_by_a_signal_has_an_end() {
    let (status, took) = own_end("60000", true);
    assert_eq!(status.code(), Some(OWN), "{status:?}");
    let expected = Duration::from_secs(2)..Duration::from_secs(20);
    assert!(expected.contains(&took), "after {took:?}");
}
