//! `signals::before_an_end_by`: some last work before a signal ends the
//! process. The process is this test binary, started again.

#![cfg(unix)]

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::time::Duration;

use pathlamp_platform::signals::{Signal, before_an_end_by, send};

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
        std::thread::sleep(Duration::from_millis(300));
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
