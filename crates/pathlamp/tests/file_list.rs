//! `pathlamp a.txt b.txt` on the real binary: the viewer shows the first
//! file with the list of the names, a `results:args` document, behind it
//! in the history (`nav.back` shows it, following an entry opens that
//! file); where there is no terminal the renderings come one after the
//! other, like `cat`.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
/// Wide enough for an entry of the list, a path under a macOS runner's
/// long `$TMPDIR`, to stay on one row: a wrapped entry takes two, and
/// `j` then moves within it rather than to the next file.
const SIZE: Size = Size {
    cols: 240,
    rows: 24,
};

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).unwrap();
}

#[cfg(not(unix))]
fn link(target: &Path, at: &Path) {
    let _ = (target, at);
}

/// A private directory with the files of the tests, removed on drop.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new() -> Scratch {
        let dir = tempfile::Builder::new().prefix("cl-fl-").tempdir().unwrap();
        fs::create_dir(dir.path().join("files")).unwrap();
        for name in ["a", "b", "c"] {
            let body: String = (1..=30).map(|n| format!("{name} line {n}\n")).collect();
            fs::write(dir.path().join("files").join(format!("{name}.txt")), body).unwrap();
        }
        // The files are reached through a link, as `/var` is a link to
        // `/private/var` on macOS.
        link(&dir.path().join("files"), &dir.path().join("via"));
        Scratch(dir)
    }

    fn path(&self, name: &str) -> String {
        // pathlamp reports canonical paths; so does the expected value.
        let root = self.0.path().join("via").canonicalize().unwrap();
        root.join(name).display().to_string()
    }

    /// The viewer started with `args`, once its first frame is up.
    fn view(&self, session: &str, args: &[&str]) -> Harness {
        let quoted: Vec<String> = args.iter().map(|a| format!("'{a}'")).collect();
        let line = format!(
            "XDG_RUNTIME_DIR='{}' exec '{}' --no-query --session {session} {}",
            self.0.path().display(),
            pathlamp().display(),
            quoted.join(" ")
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        harness
            .wait_for(|s| s.rows().last().is_some_and(|r| !r.is_empty()), TIMEOUT)
            .unwrap();
        harness
    }

    /// `pathlamp ctl COMMAND PARAMS` in `session`, retried until the
    /// socket answers; the result.
    fn ctl(&self, session: &str, command: &str, params: &[&str]) -> Value {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            let output = common::command(pathlamp())
                .args(["ctl", "--session", session, command])
                .args(params)
                .env("XDG_RUNTIME_DIR", self.0.path())
                .output()
                .unwrap();
            if output.status.code() == Some(0) {
                return serde_json::from_slice(&output.stdout).unwrap();
            }
            assert!(Instant::now() < give_up, "no answer from {session}");
            std::thread::yield_now();
        }
    }

    fn cursor(&self, session: &str) -> u64 {
        self.ctl(session, "view.info", &[])["cursor"]
            .as_u64()
            .unwrap()
    }

    /// The targets of the links of the current document, in order.
    fn targets(&self, session: &str) -> Vec<String> {
        self.ctl(session, "doc.links", &[])["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["target"].as_str().unwrap().to_owned())
            .collect()
    }

    /// The paths of the history, oldest first.
    fn history(&self, session: &str) -> Vec<String> {
        self.ctl(session, "nav.history", &[])["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["location"]["path"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

fn piped(args: &[&str]) -> Output {
    common::command(pathlamp()).args(args).output().unwrap()
}

#[test]
fn the_viewer_shows_the_first_file_and_the_list_is_behind_it() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let harness = scratch.view("l1", &[&a, &b]);
    assert_eq!(scratch.ctl("l1", "doc.info", &[])["path"], json!(a));
    scratch.ctl("l1", "nav.back", &[]);
    let info = scratch.ctl("l1", "doc.info", &[]);
    assert_eq!(info["kind"], "results");
    assert_eq!(info["path"], "results:args");
    assert_eq!(scratch.targets("l1"), [a, b]);
    quit(&harness);
}

#[test]
fn following_an_entry_of_the_list_opens_that_file() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let harness = scratch.view("l2", &[&a, &b]);
    scratch.ctl("l2", "nav.back", &[]);
    harness.send_keys("\t").unwrap();
    harness.send_keys("\t").unwrap();
    harness.send_keys("\r").unwrap();
    let give_up = Instant::now() + TIMEOUT;
    while scratch.ctl("l2", "doc.info", &[])["path"] != json!(b) {
        assert!(Instant::now() < give_up, "b.txt was never opened");
        std::thread::yield_now();
    }
    assert_eq!(scratch.history("l2"), ["results:args", &b]);
    quit(&harness);
}

/// Waits until the current document is `path`.
fn wait_for_document(scratch: &Scratch, session: &str, path: &str) {
    let give_up = Instant::now() + TIMEOUT;
    while scratch.ctl(session, "doc.info", &[])["path"] != json!(path) {
        assert!(Instant::now() < give_up, "{path} was never shown");
        std::thread::yield_now();
    }
}

#[test]
fn back_to_the_list_then_down_and_enter_opens_the_second_file() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let harness = scratch.view("l6", &[&a, &b]);
    harness.send_keys("H").unwrap();
    wait_for_document(&scratch, "l6", "results:args");
    // Each key is waited for before the next is sent: the cursor is on
    // the second entry (the list has two rows) before Enter follows it.
    harness.send_keys("j").unwrap();
    let give_up = Instant::now() + TIMEOUT;
    while scratch.cursor("l6") != 2 {
        assert!(Instant::now() < give_up, "the cursor never reached b.txt");
        std::thread::yield_now();
    }
    harness.send_keys("\r").unwrap();
    wait_for_document(&scratch, "l6", &b);
    assert_eq!(scratch.history("l6"), ["results:args", &b]);
    quit(&harness);
}

#[test]
fn the_history_holds_the_list_then_the_first_file() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let harness = scratch.view("l3", &[&a, &b]);
    assert_eq!(scratch.history("l3"), ["results:args", &a]);
    quit(&harness);
}

#[test]
fn a_line_suffix_opens_the_first_file_there_and_stays_in_the_list() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let harness = scratch.view("l4", &[&format!("{a}:5"), &b]);
    assert_eq!(scratch.cursor("l4"), 5);
    scratch.ctl("l4", "nav.back", &[]);
    assert_eq!(scratch.targets("l4"), [format!("{a}:5"), b]);
    quit(&harness);
}

#[test]
fn plus_arguments_apply_to_the_first_file_only() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let harness = scratch.view("l5", &["+G", &a, &b]);
    assert_eq!(scratch.cursor("l5"), 30);
    quit(&harness);
}

#[test]
fn dash_among_several_files_is_a_usage_error_with_status_2() {
    let scratch = Scratch::new();
    let a = scratch.path("a.txt");
    for args in [[a.as_str(), "-"], ["-", a.as_str()]] {
        let output = piped(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn a_missing_first_file_ends_the_run_with_status_1_and_the_terminal_untouched() {
    let scratch = Scratch::new();
    let (missing, b) = (scratch.path("absent.txt"), scratch.path("b.txt"));
    let harness = Harness::spawn(
        pathlamp(),
        &["--no-socket", &missing, &b],
        SIZE,
        Options::default(),
    )
    .unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 1);
}

#[test]
fn without_a_terminal_the_renderings_come_one_after_the_other() {
    let scratch = Scratch::new();
    let (a, b) = (scratch.path("a.txt"), scratch.path("b.txt"));
    let both = piped(&[&a, &b]);
    assert_eq!(both.status.code(), Some(0));
    let render = |file: &str| {
        let output = piped(&["render", file]);
        assert_eq!(output.status.code(), Some(0));
        output.stdout
    };
    let mut expected = render(&a);
    expected.extend(render(&b));
    assert_eq!(both.stdout, expected);
    assert!(both.stderr.is_empty());
}

#[test]
fn without_a_terminal_a_missing_file_goes_to_stderr_and_the_others_print() {
    let scratch = Scratch::new();
    let (a, missing, c) = (
        scratch.path("a.txt"),
        scratch.path("absent.txt"),
        scratch.path("c.txt"),
    );
    let output = piped(&[&a, &missing, &c]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("a line 1"));
    assert!(text.contains("c line 30"));
    assert!(!text.contains("absent"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("absent.txt"));
}
