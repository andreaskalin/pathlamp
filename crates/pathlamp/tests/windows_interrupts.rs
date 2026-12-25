//! Ctrl-Break, Ctrl-C and the closing of the console, for the viewer and
//! for the programs it hands the terminal to, on the built binary in a
//! pseudo-console. These tests only exist on Windows, and run on the
//! Windows CI job. What is decided for each event is tested on every
//! system (`console_events` of `pathlamp-platform`).
#![cfg(windows)]

mod pseudo_console;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Screen};
use pathlamp_term::lifecycle;
use pseudo_console::{
    DEADLINE, MARKER, PATHLAMP, SIZE, after, break_key, in_the_harness, press_break, send_break,
    start, start_child, wait, wait_shell_end,
};

/// Where a child writes that its clean-up ran.
const CLEANED: &str = "INTERRUPT_TEST_CLEANED";

/// How long a child waits for what ends it: longer than the test waits
/// for it to be ended.
const LONGER: Duration = Duration::from_secs(60);

/// A document, and names for files beside it.
struct Desk {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("cl-int-")
            .tempdir()
            .unwrap();
        let mut text = "# Title\n\n".to_owned();
        for n in 1..=200 {
            text.push_str(&format!("- item {n:03}\n"));
        }
        fs::write(temp.path().join("doc.md"), text).unwrap();
        Desk {
            dir: temp.path().to_owned(),
            _temp: temp,
        }
    }

    fn file(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    /// A shell running the viewer on the document with `args` before it,
    /// once the document is there. [`Desk::press_break`] works in it.
    #[track_caller]
    fn view(&self, args: &[&str], env: &[(&str, &str)]) -> Harness {
        let (document, key) = (self.file("doc.md"), self.file("break"));
        let args = [args, &[document.as_str()]].concat();
        let env = [env, &[break_key(&key)]].concat();
        let terminal = start(&args, &env, None);
        wait(&terminal, "the document", opened);
        terminal
    }

    #[track_caller]
    fn press_break(&self) {
        press_break(&self.file("break"));
    }
}

/// The start of the document is on the screen, under the bar at the top.
fn opened(screen: &Screen) -> bool {
    screen.rows()[1] == "# Title" && screen.contains("item 010")
}

/// The viewer ended with `status` and the shell has its console back:
/// the modes, the screen, the cursor, and no reports of mouse or paste.
#[track_caller]
fn assert_given_back(terminal: &Harness, status: &str) {
    let screen = wait_shell_end(terminal);
    assert_eq!(after(&screen, "status:"), status, "{screen}");
    assert_eq!(
        after(&screen, "modes-after:"),
        after(&screen, "modes-before:"),
        "the console's modes are not as before:\n{screen}"
    );
    assert_eq!(after(&screen, "cursor-visible:"), "true", "{screen}");
    assert!(
        screen.contains(MARKER) && !screen.contains("item 0"),
        "the shell's screen is not back:\n{screen}"
    );
    // What the terminal around the console was told.
    let mut outer = vt100::Parser::new(SIZE.rows, SIZE.cols, 0);
    outer.process(&terminal.output());
    let outer = outer.screen();
    assert!(!outer.alternate_screen(), "the alternate screen is shown");
    assert!(!outer.hide_cursor(), "the cursor is hidden");
    assert!(!outer.bracketed_paste(), "pastes are bracketed");
    assert_eq!(
        outer.mouse_protocol_mode(),
        vt100::MouseProtocolMode::None,
        "the mouse is reported"
    );
}

/// The exit status of `pathlamp ctl` asking `session` something.
#[track_caller]
fn ask(session: &str) -> ExitStatus {
    let mut child = Command::new(PATHLAMP)
        .args(["ctl", "--session", session, "term.caps"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait()));
    receiver
        .recv_timeout(DEADLINE)
        .expect("`pathlamp ctl` did not end in time")
        .unwrap()
}

/// Waits until the child has written `file`, and returns what it wrote.
#[track_caller]
fn wait_written(file: &str) -> String {
    let end = Instant::now() + DEADLINE;
    loop {
        match fs::read_to_string(file) {
            Ok(text) if !text.is_empty() => return text,
            _ if Instant::now() >= end => panic!("the clean-up did not run: no {file}"),
            _ => thread::sleep(Duration::from_millis(20)),
        }
    }
}

// Ctrl-Break in the viewer.

#[test]
fn ctrl_break_ends_the_viewer_and_the_shell_has_its_console_back() {
    let desk = Desk::new();
    let terminal = desk.view(&[], &[]);
    desk.press_break();
    assert_given_back(&terminal, "130");
}

#[test]
fn after_ctrl_break_the_control_pipe_is_gone() {
    let desk = Desk::new();
    let session = format!("cl-int-{}", std::process::id());
    let terminal = desk.view(&["--session", &session], &[]);
    assert_eq!(ask(&session).code(), Some(0), "the session answers");
    desk.press_break();
    assert_given_back(&terminal, "130");
    assert_eq!(ask(&session).code(), Some(3), "there is no session");
}

/// What `SIGTERM` runs on a Unix, once the terminal is given back.
#[test]
fn ctrl_break_runs_the_clean_up_once_the_terminal_is_given_back() {
    let desk = Desk::new();
    let cleaned = desk.file("cleaned");
    let _terminal = start_child("child_enters_and_is_interrupted", &[(CLEANED, &cleaned)]);
    assert_eq!(wait_written(&cleaned), "entered: false");
}

// The children.

/// Takes the terminal as the viewer does, with a clean-up that writes to
/// the file [`CLEANED`] names. `false`, and nothing done, outside the
/// harness.
fn enter_with_a_clean_up() -> bool {
    let Some(file) = std::env::var_os(CLEANED) else {
        return false;
    };
    if !in_the_harness() {
        return false;
    }
    lifecycle::on_signal_exit(move || {
        let _ = fs::write(&file, format!("entered: {}", lifecycle::entered()));
    });
    lifecycle::enter().unwrap();
    true
}

#[test]
#[ignore = "a child of the tests above"]
fn child_enters_and_is_interrupted() {
    if enter_with_a_clean_up() {
        send_break();
        thread::sleep(LONGER);
    }
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
