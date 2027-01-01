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
    b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[6;20;9t\x1b[?62;22cG";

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

    /// Types a line at the program once it runs; what it has read.
    fn line_read_by_the_program(&self) -> String {
        let begun = Instant::now();
        while !self.path("started").exists() {
            assert!(begun.elapsed() < TIMEOUT, "the program did not start");
            sleep(Duration::from_millis(10));
        }
        self.harness.send_keys("a line\r").unwrap();
        loop {
            match fs::read_to_string(self.path("got")) {
                Ok(got) if !got.is_empty() => break got,
                _ => assert!(begun.elapsed() < TIMEOUT, "the program read nothing"),
            }
            sleep(Duration::from_millis(10));
        }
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

/// Later than the viewer has seen what came before, and well within the
/// half second it waits before a suspend.
const ON_ITS_WAY: Duration = Duration::from_millis(100);

#[test]
fn quitting_after_an_answer_is_fast_although_one_was_lost_before() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    // Nothing answers this one.
    viewer.asks(60, 18);
    sleep(QUERY_TIMEOUT + Duration::from_millis(500));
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
    assert_eq!(viewer.line_read_by_the_program(), "a line");
}

/// Nothing answers, and the reader has said that an answer may take long.
#[test]
fn ctrl_z_waits_for_an_answer_for_half_a_second_at_most() {
    let viewer = Viewer::start();
    viewer.asks(60, 18);
    let begun = Instant::now();
    viewer.harness.send_raw(b"\x1a").unwrap();
    viewer.wait_until_stopped();
    let took = begun.elapsed();
    assert!(took < QUERY_TIMEOUT / 2, "{took:?}");
}

/// The first answer comes in time, and those to the later sizes are on
/// their way.
#[test]
fn ctrl_z_after_several_resizes_waits_for_all_their_answers() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    for cols in [60, 62, 64] {
        viewer.asks(cols, 18);
    }
    harness.send_raw(ANSWER).unwrap();
    sleep(Duration::from_millis(30));
    harness.send_raw(b"\x1a").unwrap();
    for _ in 0..2 {
        sleep(Duration::from_millis(50));
        harness.send_raw(ANSWER).unwrap();
    }
    viewer.wait_until_stopped();
    sleep(ON_ITS_WAY);
    let screen = harness.screen().to_string();
    assert!(!screen.contains(TYPED), "{screen}");
}

#[test]
fn a_program_in_the_foreground_after_several_resizes_waits_for_all_their_answers() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    for cols in [60, 62, 64] {
        viewer.asks(cols, 18);
    }
    harness.send_raw(ANSWER).unwrap();
    sleep(Duration::from_millis(30));
    harness.send_keys("z").unwrap();
    // Longer than the terminal must be quiet for.
    for _ in 0..2 {
        sleep(Duration::from_millis(200));
        harness.send_raw(ANSWER).unwrap();
    }
    assert_eq!(viewer.line_read_by_the_program(), "a line");
}

const ENTER: &[u8] = b"\x1b[?1049h";

/// `fg`, after which the viewer is there and stays.
#[track_caller]
fn stays_after_fg(viewer: &Viewer) {
    let harness = &viewer.harness;
    let entered = count(&harness.output(), ENTER);
    // Ctrl-U takes back what may have been typed at the shell.
    harness.send_keys("\x15fg\r").unwrap();
    harness
        .wait_for_output(|bytes| count(bytes, ENTER) > entered, TIMEOUT)
        .unwrap();
    // It has asked again, and nothing answers: another suspend would wait
    // for that first.
    sleep(Duration::from_millis(2000));
    let screen = harness.screen();
    assert!(
        screen.contains("Paragraph") || screen.contains("The end."),
        "stopped again, or gone:\n{screen}"
    );
}

/// Nothing happens at the first, so it is typed again.
#[test]
fn ctrl_z_typed_twice_while_an_answer_is_waited_for_suspends_once() {
    let viewer = Viewer::start();
    viewer.asks(60, 18);
    viewer.harness.send_raw(b"\x1a").unwrap();
    sleep(ON_ITS_WAY);
    viewer.harness.send_raw(b"\x1a").unwrap();
    viewer.wait_until_stopped();
    stays_after_fg(&viewer);
    // And one after it suspends again.
    let stopped = count(&viewer.harness.output(), b"Stopped");
    viewer.harness.send_raw(b"\x1a").unwrap();
    viewer
        .harness
        .wait_for_output(|bytes| count(bytes, b"Stopped") > stopped, TIMEOUT)
        .unwrap();
}

#[test]
fn a_sigtstp_while_ctrl_z_waits_for_an_answer_suspends_once() {
    let viewer = Viewer::start();
    viewer.asks(60, 18);
    viewer.harness.send_raw(b"\x1a").unwrap();
    sleep(ON_ITS_WAY);
    viewer.harness.signal_foreground(Signal::Tstp).unwrap();
    viewer.wait_until_stopped();
    stays_after_fg(&viewer);
}

#[test]
fn two_sigtstp_while_an_answer_is_waited_for_suspend_once() {
    let viewer = Viewer::start();
    viewer.asks(60, 18);
    for _ in 0..2 {
        viewer.harness.signal_foreground(Signal::Tstp).unwrap();
        sleep(ON_ITS_WAY);
    }
    viewer.wait_until_stopped();
    stays_after_fg(&viewer);
}

/// Typed for the shell; the viewer must not take it for its own key.
#[test]
fn a_q_typed_after_ctrl_z_does_not_quit_the_viewer_after_fg() {
    let viewer = Viewer::start();
    viewer.asks(60, 18);
    viewer.harness.send_raw(b"\x1a").unwrap();
    sleep(ON_ITS_WAY);
    viewer.harness.send_raw(b"q").unwrap();
    viewer.wait_until_stopped();
    stays_after_fg(&viewer);
}

/// Whoever continues the process has taken the stop back: the terminal is
/// not to be given away, or nobody would take it again.
#[test]
fn a_sigcont_while_a_sigtstp_waits_for_an_answer_leaves_the_viewer_there() {
    let viewer = Viewer::start();
    let harness = &viewer.harness;
    viewer.asks(60, 18);
    harness.signal_foreground(Signal::Tstp).unwrap();
    sleep(ON_ITS_WAY);
    harness.signal_foreground(Signal::Cont).unwrap();
    // Longer than it waits for the answer.
    sleep(Duration::from_millis(1500));
    let screen = harness.screen().to_string();
    assert!(
        screen.contains("Paragraph") || screen.contains("The end."),
        "the viewer is not on the screen:\n{screen}"
    );
    assert_eq!(count(&harness.output(), b"Stopped"), 0, "{screen}");
}
