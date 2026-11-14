//! Selecting with the mouse in the real viewer on a PTY: raw SGR press,
//! motion and release reports written to the terminal select text and,
//! with `tui.copy_on_select` on, copy it on release, through the real `clip.copy` with a `command:`
//! policy whose program writes its standard input to a file. Every wait
//! has a timeout.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };
const WORDS: &str = "alpha beta gamma\nsecond line here\n";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-mouse-select-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let sink = dir.join("sink");
        fs::write(&sink, "#!/bin/sh\ncat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"\n").unwrap();
        fs::set_permissions(&sink, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(dir.join("words.txt"), WORDS).unwrap();
        Scratch(dir)
    }

    fn out(&self) -> PathBuf {
        self.0.join("out")
    }

    fn ctl(&self, session: &str, method: &str, params: &Value) -> Output {
        common::command(codeless())
            .args(["ctl", "--session", session, method, "--json"])
            .arg(params.to_string())
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }

    fn ok(&self, session: &str, method: &str, params: Value) -> Value {
        let output = self.ctl(session, method, &params);
        assert_eq!(output.status.code(), Some(0), "{method}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// The selection's text, or `None` while there is no selection.
    fn selected(&self, session: &str) -> Option<String> {
        let output = self.ctl(session, "sel.get", &json!({}));
        match output.status.code() {
            Some(0) => {
                let got: Value = serde_json::from_slice(&output.stdout).unwrap();
                Some(got["text"].as_str().unwrap().to_owned())
            }
            _ => None,
        }
    }

    fn until(&self, mut condition: impl FnMut() -> bool, what: &str) {
        let give_up = Instant::now() + TIMEOUT;
        while !condition() {
            assert!(Instant::now() < give_up, "timed out: {what}");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn handed(&self) -> Vec<u8> {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            if let Ok(bytes) = fs::read(self.out()) {
                return bytes;
            }
            assert!(
                Instant::now() < give_up,
                "the clipboard program got nothing"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The viewer on the scratch file; `copying` turns `tui.copy_on_select`
/// on for the run.
fn view(scratch: &Scratch, session: &str, copying: bool) -> Harness {
    let policy = format!(
        "clipboard=command:{} {}",
        scratch.0.join("sink").display(),
        scratch.out().display()
    );
    let copy = if copying {
        "--set tui.copy_on_select=true"
    } else {
        ""
    };
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec '{}' --no-query --set '{policy}' {copy} --session {session} '{}'",
        scratch.0.display(),
        codeless().display(),
        scratch.0.join("words.txt").display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| s.rows().last().is_some_and(|r| !r.is_empty()), TIMEOUT)
        .unwrap();
    scratch.until(
        || scratch.ctl(session, "view.info", &json!({})).status.code() == Some(0),
        "the viewer answers",
    );
    harness
}

fn send(harness: &Harness, reports: &str) {
    harness.send_raw(reports.as_bytes()).unwrap();
}

/// "alpha beta gamma": `b` of beta is column 7 of row 2, `g` of gamma 12.
const PRESS: &str = "\x1b[<0;7;2M";
const MOTION: &str = "\x1b[<32;9;2M\x1b[<32;12;2M";
const RELEASE: &str = "\x1b[<0;12;2m";

#[test]
fn with_the_option_on_a_press_motion_and_release_copy_the_dragged_text_and_keep_the_selection() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "s1", true);

    send(&harness, &format!("{PRESS}{MOTION}{RELEASE}"));

    assert_eq!(scratch.handed(), b"beta g");
    assert_eq!(scratch.selected("s1").as_deref(), Some("beta g"));
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn by_default_a_press_motion_and_release_copy_nothing_and_the_selection_stands() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "s4", false);

    send(&harness, &format!("{PRESS}{MOTION}{RELEASE}"));

    scratch.until(
        || scratch.selected("s4").as_deref() == Some("beta g"),
        "the selection stands",
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(!scratch.out().exists(), "the clipboard program got text");
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn while_the_button_is_held_the_selection_follows_the_pointer_and_nothing_is_copied() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "s2", true);

    send(&harness, &format!("{PRESS}{MOTION}"));

    scratch.until(
        || scratch.selected("s2").as_deref() == Some("beta g"),
        "the selection follows",
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !scratch.out().exists(),
        "nothing is copied before the release"
    );
    send(&harness, RELEASE);
    assert_eq!(scratch.handed(), b"beta g");
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn a_click_on_one_cell_clears_a_selection_and_copies_nothing() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "s3", false);
    scratch.ok(
        "s3",
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 5}}}),
    );
    assert_eq!(scratch.selected("s3").as_deref(), Some("alpha"));

    send(&harness, "\x1b[<0;3;3M\x1b[<0;3;3m");

    scratch.until(|| scratch.selected("s3").is_none(), "the click clears it");
    std::thread::sleep(Duration::from_millis(300));
    assert!(!scratch.out().exists(), "the clipboard program got text");
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn two_quick_clicks_on_a_word_copy_it_and_a_third_selects_the_line() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "s5", true);
    let click = "\x1b[<0;8;2M\x1b[<0;8;2m";

    send(&harness, &format!("{click}{click}"));

    assert_eq!(scratch.handed(), b"beta");
    assert_eq!(scratch.selected("s5").as_deref(), Some("beta"));
    send(&harness, click);
    scratch.until(
        || scratch.selected("s5").as_deref() == Some("alpha beta gamma"),
        "the third click selects the line",
    );
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}
