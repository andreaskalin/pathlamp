//! Mode 1004, on the real binary in a PTY: the terminal is asked for
//! focus reports with the mouse modes, and not left asking after any way
//! out: the end, a signal, a suspend, an external program and a panic.
//! What the reports do to a click is told once through the whole viewer.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Screen, Signal, Size};
use serde_json::{Value, json};

/// Generous, so a loaded machine does not fail a test; every wait ends as
/// soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const FOCUS_ON: &str = "\x1b[?1004h";
const FOCUS_OFF: &str = "\x1b[?1004l";

/// What the viewer's screen shows of [`TEXT`].
const SHOWN: &str = "gamma three";
const TEXT: &str = "alpha one\n\ngamma three\ndelta four\n";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A directory with the document, the socket and what else a test writes.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-foc-", "/run/pathlamp/foc.sock");
        fs::create_dir_all(dir.path().join("run")).unwrap();
        fs::write(dir.path().join("words.txt"), TEXT).unwrap();
        Scratch(dir)
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    /// The shell's command line that becomes the viewer on the document.
    fn line(&self, args: &str) -> String {
        format!(
            "XDG_RUNTIME_DIR='{}' exec '{}' --no-query {args} '{}'",
            self.root().join("run").display(),
            pathlamp().display(),
            self.root().join("words.txt").display()
        )
    }

    /// The viewer as the direct child, with `env` besides, once it shows
    /// the document.
    fn view(&self, args: &str, env: &[(&str, &str)]) -> Harness {
        let options = Options {
            no_query: false,
            env: env
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            ..Options::default()
        };
        let line = self.line(args);
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        wait(&harness, |s| s.contains(SHOWN));
        harness
    }

    fn ctl(&self, method: &str, params: &Value) -> Output {
        common::command(pathlamp())
            .args(["ctl", "--session", "foc", method, "--json"])
            .arg(params.to_string())
            .env("XDG_RUNTIME_DIR", self.root().join("run"))
            .output()
            .unwrap()
    }

    /// Returns once the session answers. It asks in a loop of its own: a
    /// wait of the harness asks again only when output comes.
    #[track_caller]
    fn answers(&self) {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            let output = self.ctl("view.info", &json!({}));
            if output.status.code() == Some(0) {
                return;
            }
            assert!(Instant::now() < give_up, "no answer: {output:?}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn ok(&self, method: &str, params: Value) -> Value {
        let output = self.ctl(method, &params);
        assert_eq!(output.status.code(), Some(0), "{method}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

#[track_caller]
fn wait(harness: &Harness, done: impl Fn(&Screen) -> bool) {
    if let Err(error) = harness.wait_for(done, TIMEOUT) {
        panic!("{error}");
    }
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// Whether the terminal is left asked for focus reports by `bytes`.
fn asked(bytes: &str) -> bool {
    bytes.rfind(FOCUS_ON) > bytes.rfind(FOCUS_OFF)
}

/// The reports were asked for, and are not any more.
#[track_caller]
fn assert_asked_and_given_back(bytes: &str) {
    assert!(bytes.contains(FOCUS_ON), "{bytes:?}");
    assert!(!asked(bytes), "{bytes:?}");
}

/// The write that takes the terminal may still be on its way when the
/// screen shows the document.
#[track_caller]
fn wait_asked(harness: &Harness) {
    let done = |bytes: &[u8]| asked(&String::from_utf8_lossy(bytes));
    if let Err(error) = harness.wait_for_output(done, TIMEOUT) {
        panic!("{error}\n{:?}", written(harness));
    }
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn the_viewer_asks_for_focus_reports() {
    let scratch = Scratch::new();
    let harness = scratch.view("--no-socket", &[]);
    wait_asked(&harness);
    quit(&harness);
}

#[test]
fn the_end_gives_the_focus_reports_back() {
    let scratch = Scratch::new();
    let harness = scratch.view("--no-socket", &[]);
    quit(&harness);
    assert_asked_and_given_back(&written(&harness));
}

#[test]
fn a_signal_that_ends_it_gives_the_focus_reports_back() {
    for (signal, code) in [(Signal::Term, 128 + 15), (Signal::Hup, 128 + 1)] {
        let scratch = Scratch::new();
        let harness = scratch.view("--no-socket", &[]);
        harness.signal(signal).unwrap();
        assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), code);
        assert_asked_and_given_back(&written(&harness));
    }
}

#[cfg(debug_assertions)]
#[test]
fn a_panic_gives_the_focus_reports_back() {
    let harness = Harness::spawn(pathlamp(), &["--debug-panic"], SIZE, Options::default()).unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 101);
    assert_asked_and_given_back(&written(&harness));
}

/// Whether the shell's prompt (`$`, or `#` for root) is the last line with
/// anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let mut rows = screen.rows().iter().rev();
    rows.find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

#[test]
fn a_suspend_gives_the_focus_reports_back_and_resuming_asks_again() {
    let scratch = Scratch::new();
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let shell = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &shell, SIZE, options).unwrap();
    wait(&harness, prompt_last);
    let command = format!(
        "'{}' --no-query --no-socket '{}'\r",
        pathlamp().display(),
        scratch.root().join("words.txt").display()
    );
    harness.send_keys(&command).unwrap();
    wait(&harness, |s| s.contains(SHOWN));
    wait_asked(&harness);

    harness.send_raw(&[0x1a]).unwrap();
    wait(&harness, |s| s.contains("Stopped") && prompt_last(s));
    assert_asked_and_given_back(&written(&harness));

    harness.send_keys("fg\r").unwrap();
    wait(&harness, |s| s.contains(SHOWN));
    wait_asked(&harness);
    harness.send_keys("q").unwrap();
    wait(&harness, |s| !s.contains(SHOWN) && prompt_last(s));
    assert_asked_and_given_back(&written(&harness));
}

#[test]
fn an_editor_has_the_terminal_without_focus_reports() {
    const PROMPT: &str = "QUOKKA>";
    let scratch = Scratch::new();
    let bin = scratch.root().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let editor = bin.join("vim");
    fs::write(
        &editor,
        format!("#!/bin/sh\nprintf '{PROMPT} '\nread line\n"),
    )
    .unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let harness = scratch.view("--no-socket", &[("EDITOR", "vim"), ("PATH", &path)]);
    wait_asked(&harness);

    harness.send_keys("E").unwrap();
    wait(&harness, |s| s.contains(PROMPT));
    assert_asked_and_given_back(&written(&harness));

    harness.send_keys("done\r").unwrap();
    wait(&harness, |s| s.contains(SHOWN) && !s.contains(PROMPT));
    wait_asked(&harness);
    quit(&harness);
    assert_asked_and_given_back(&written(&harness));
}

/// A click on the empty line 2: the second row below the breadcrumbs.
const CLICK: &str = "\x1b[<0;1;3M\x1b[<0;1;3m";

/// The viewer with `alpha` selected, then sent `reports` in one write and
/// a `:`; once the prompt the `:` opens is up, what was sent before it has
/// been taken.
fn clicked(scratch: &Scratch, env: &[(&str, &str)], reports: &str) -> (Harness, Value) {
    let harness = scratch.view("--session foc", env);
    scratch.answers();
    scratch.ok(
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 5}}}),
    );
    let cursor = scratch.ok("view.cursor", json!({}));
    wait(&harness, |s| s.contains("alpha"));
    harness.send_raw(reports.as_bytes()).unwrap();
    harness.send_keys(":").unwrap();
    wait(&harness, |s| {
        s.rows()
            .last()
            .is_some_and(|row| row.trim_start().starts_with(':'))
    });
    (harness, cursor)
}

#[test]
fn the_click_that_brings_the_focus_back_leaves_the_selection_and_the_cursor() {
    let scratch = Scratch::new();
    let (_harness, cursor) = clicked(&scratch, &[], &format!("\x1b[O\x1b[I{CLICK}"));
    assert_eq!(scratch.ok("sel.get", json!({}))["text"], "alpha");
    assert_eq!(scratch.ok("view.cursor", json!({})), cursor);
}

/// As in zellij: a press in the viewer let go in another pane, and the
/// release alone of the click that comes back.
#[test]
fn a_press_let_go_elsewhere_makes_no_drag_of_the_click_that_comes_back() {
    let scratch = Scratch::new();
    let reports = "\x1b[<0;1;3M\x1b[O\x1b[I\x1b[<0;3;5m";
    let (_harness, cursor) = clicked(&scratch, &[], reports);
    assert_eq!(scratch.ok("sel.get", json!({}))["text"], "alpha");
    assert_eq!(scratch.ok("view.cursor", json!({})), cursor);
}

#[test]
fn inside_tmux_a_click_leaves_the_selection() {
    let scratch = Scratch::new();
    let env = [("TMUX", "/nowhere/tmux-1/default,1,0")];
    let (_harness, cursor) = clicked(&scratch, &env, &format!("\x1b[O{CLICK}"));
    assert_eq!(scratch.ok("sel.get", json!({}))["text"], "alpha");
    assert_eq!(scratch.ok("view.cursor", json!({})), cursor);
}

#[test]
fn guard_focus_reports_in_two_reads_are_not_typed_into_the_prompt() {
    let scratch = Scratch::new();
    let harness = scratch.view("--no-socket", &[]);
    harness.send_keys(":").unwrap();
    wait(&harness, |s| {
        s.rows()
            .last()
            .is_some_and(|row| row.trim_start().starts_with(':'))
    });
    harness.send_bytewise(b"\x1b[I\x1b[O").unwrap();
    harness.send_keys("zq").unwrap();
    wait(&harness, |s| {
        s.rows()
            .last()
            .is_some_and(|row| row.trim_start().starts_with(":zq"))
    });
}

#[test]
fn guard_without_the_mouse_no_focus_reports_are_asked_for() {
    for args in [
        "--no-socket --mouse=never",
        "--no-socket --set term.mouse=never",
    ] {
        let scratch = Scratch::new();
        let harness = scratch.view(args, &[]);
        quit(&harness);
        let bytes = written(&harness);
        assert!(!bytes.contains("\x1b[?1004"), "{args}: {bytes:?}");
    }
}

#[test]
fn the_focus_reports_go_off_and_on_with_the_mouse_and_stay_off_after_an_editor() {
    const PROMPT: &str = "QUOKKA>";
    let scratch = Scratch::new();
    let bin = scratch.root().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let editor = bin.join("vim");
    fs::write(
        &editor,
        format!("#!/bin/sh\nprintf '{PROMPT} '\nread line\n"),
    )
    .unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let harness = scratch.view("--session foc", &[("EDITOR", "vim"), ("PATH", &path)]);
    wait_asked(&harness);
    scratch.answers();
    let given_back = |harness: &Harness| {
        let done = |bytes: &[u8]| !asked(&String::from_utf8_lossy(bytes));
        if let Err(error) = harness.wait_for_output(done, TIMEOUT) {
            panic!("{error}\n{:?}", written(harness));
        }
    };

    scratch.ok("term.mouse", json!({ "enabled": false }));
    given_back(&harness);
    scratch.ok("term.mouse", json!({ "enabled": true }));
    wait_asked(&harness);
    scratch.ok("term.mouse", json!({ "enabled": false }));
    given_back(&harness);
    let times = written(&harness).matches(FOCUS_ON).count();

    harness.send_keys("E").unwrap();
    wait(&harness, |s| s.contains(PROMPT));
    harness.send_keys("done\r").unwrap();
    wait(&harness, |s| s.contains(SHOWN) && !s.contains(PROMPT));
    quit(&harness);

    let bytes = written(&harness);
    assert_eq!(bytes.matches(FOCUS_ON).count(), times, "{bytes:?}");
    assert!(!asked(&bytes), "{bytes:?}");
}
