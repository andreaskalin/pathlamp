//! The terminal's answer to a question that is still open when the viewer
//! gives the terminal away, by Ctrl-Z, to a program or at the end: it is
//! waited for, not typed at the shell, and not longer than it is owed.
#![cfg(unix)]

use std::fmt::Write;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Screen, Signal, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its condition holds.
const TIMEOUT: Duration = Duration::from_secs(20);

/// How long the viewer waits for an answer.
const QUERY_TIMEOUT: Duration = Duration::from_millis(3000);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The query for the size of a cell in pixels.
const CELL_SIZE: &[u8] = b"\x1b[16t";

/// An answer to it, and what it looks like when it is typed.
const ANSWER: &[u8] = b"\x1b[6;26;12t";
const TYPED: &str = "26;12t";

/// What a terminal that shows pictures answers, and `G`: once the end
/// of the document is on the screen, the replies have been read.
const REPLIES_AND_G: &[u8] =
    b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[6;20;9t\x1b[?62;22cG";

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

/// Whether the shell's prompt (`$`, or `#` for root, as in a CI
/// container) is the last line with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    screen
        .rows()
        .iter()
        .rev()
        .find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

/// The viewer under a shell, at the end of its document, in a terminal
/// that shows pictures and has answered the first questions.
struct Viewer {
    harness: Harness,
    dir: tempfile::TempDir,
}

impl Viewer {
    fn start() -> Viewer {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-answers-")
            .tempdir()
            .unwrap();
        let mut text = String::new();
        for n in 1..=60 {
            write!(text, "Paragraph {n}.\n\n").unwrap();
        }
        text.push_str("The end.\n");
        let path = |name: &str| dir.path().join(name);
        fs::write(path("notes.md"), text).unwrap();
        // The program that `z` gives the terminal to.
        fs::write(
            path("program"),
            format!(
                "#!/bin/sh\n: > '{}'\nread line\nprintf '%s' \"$line\" > '{}'\n",
                path("started").display(),
                path("got").display()
            ),
        )
        .unwrap();
        fs::set_permissions(path("program"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            path("config.toml"),
            format!(
                "[commands.fg]\nrun = \"{}\"\nmode = \"foreground\"\n\n\
                 [keys.document]\n\"z\" = \"user.fg\"\n",
                path("program").display()
            ),
        )
        .unwrap();

        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let shell = &["+o", "emacs", "+o", "vi", "-i"];
        let harness = Harness::spawn(Path::new("/bin/sh"), shell, SIZE, options).unwrap();
        harness.wait_for(prompt_last, TIMEOUT).unwrap();
        let line = format!(
            "XDG_RUNTIME_DIR='{}' '{}' --query-timeout {} --config '{}' '{}'\r",
            dir.path().display(),
            env!("CARGO_BIN_EXE_pathlamp"),
            QUERY_TIMEOUT.as_millis(),
            path("config.toml").display(),
            path("notes.md").display()
        );
        harness.send_keys(&line).unwrap();
        harness
            .wait_for(|s| s.contains("Paragraph 1."), TIMEOUT)
            .unwrap();
        harness.send_raw(REPLIES_AND_G).unwrap();
        harness
            .wait_for(|s| s.contains("The end."), TIMEOUT)
            .unwrap();
        Viewer { harness, dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn wait_until_stopped(&self) {
        self.harness
            .wait_for(|s| s.contains("Stopped") && prompt_last(s), TIMEOUT)
            .unwrap();
    }

    /// Resizes the window and waits until the viewer has asked for the
    /// size of a cell.
    fn asks(&self, cols: u16, rows: u16) {
        let asked = count(&self.harness.output(), CELL_SIZE);
        self.harness.resize(Size { cols, rows }).unwrap();
        self.harness
            .wait_for_output(|bytes| count(bytes, CELL_SIZE) == asked + 1, TIMEOUT)
            .unwrap();
    }
}

/// The viewer has long done what was asked of it, if it does not wait.
const ON_ITS_WAY: Duration = Duration::from_millis(500);

#[test]
fn quitting_after_an_answer_is_fast_although_one_was_lost_before() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    // Nothing answers this one.
    viewer.asks(60, 18);
    sleep(QUERY_TIMEOUT + ON_ITS_WAY);
    viewer.asks(70, 20);
    harness.send_raw(ANSWER).unwrap();
    sleep(Duration::from_millis(200));
    let begun = Instant::now();
    harness.send_keys("q").unwrap();
    harness
        .wait_for(|s| !s.contains("The end.") && prompt_last(s), TIMEOUT)
        .unwrap();
    let took = begun.elapsed();
    assert!(took < QUERY_TIMEOUT / 2, "{took:?}");
}

#[test]
fn an_answer_on_its_way_is_not_typed_at_the_shell_by_ctrl_z() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    viewer.asks(60, 18);
    harness.send_raw(b"\x1a").unwrap();
    sleep(ON_ITS_WAY);
    harness.send_raw(ANSWER).unwrap();
    viewer.wait_until_stopped();
    harness.send_keys("echo here\r").unwrap();
    harness
        .wait_for(|s| s.rows().iter().any(|row| row == "here"), TIMEOUT)
        .unwrap();
    let screen = harness.screen().to_string();
    assert!(!screen.contains(TYPED), "{screen}");
}

#[test]
fn an_answer_on_its_way_is_not_typed_at_the_shell_by_a_sigtstp() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    viewer.asks(60, 18);
    harness.signal_foreground(Signal::Tstp).unwrap();
    sleep(ON_ITS_WAY);
    harness.send_raw(ANSWER).unwrap();
    viewer.wait_until_stopped();
    harness.send_keys("echo here\r").unwrap();
    harness
        .wait_for(|s| s.rows().iter().any(|row| row == "here"), TIMEOUT)
        .unwrap();
    let screen = harness.screen().to_string();
    assert!(!screen.contains(TYPED), "{screen}");
}

#[test]
fn an_answer_on_its_way_is_not_typed_at_a_program_in_the_foreground() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    viewer.asks(60, 18);
    harness.send_keys("z").unwrap();
    sleep(ON_ITS_WAY);
    harness.send_raw(ANSWER).unwrap();
    let begun = Instant::now();
    while !viewer.path("started").exists() {
        assert!(begun.elapsed() < TIMEOUT, "the program did not start");
        sleep(Duration::from_millis(10));
    }
    harness.send_keys("a line\r").unwrap();
    let got = loop {
        match fs::read_to_string(viewer.path("got")) {
            Ok(got) if !got.is_empty() => break got,
            _ => assert!(begun.elapsed() < TIMEOUT, "the program read nothing"),
        }
        sleep(Duration::from_millis(10));
    };
    assert_eq!(got, "a line");
}

/// Nothing answers.
#[test]
fn ctrl_z_waits_for_an_answer_no_longer_than_the_timeout() {
    let viewer = Viewer::start();
    viewer.asks(60, 18);
    let begun = Instant::now();
    viewer.harness.send_raw(b"\x1a").unwrap();
    viewer.wait_until_stopped();
    let took = begun.elapsed();
    assert!(took < QUERY_TIMEOUT + Duration::from_secs(2), "{took:?}");
}
