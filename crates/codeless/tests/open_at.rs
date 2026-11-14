//! `codeless +N FILE`, `codeless +/PATTERN FILE` and `codeless
//! FILE:LINE:COL` on the real binary: the viewer opens with the cursor
//! on that line (`view.info`, asked through `codeless ctl`), and where
//! there is no terminal the position is accepted and ignored.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A private directory with the files of the tests, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-open-at-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("sub")).unwrap();
        let numbered = |count: usize, special: &[(usize, &str)]| -> String {
            (1..=count)
                .map(|n| {
                    let text = special
                        .iter()
                        .find(|(at, _)| *at == n)
                        .map_or_else(|| format!("line {n}"), |(_, text)| (*text).to_owned());
                    format!("{text}\n")
                })
                .collect()
        };
        fs::write(dir.join("long.txt"), numbered(200, &[])).unwrap();
        fs::write(dir.join("fifty.txt"), numbered(50, &[])).unwrap();
        fs::write(
            dir.join("todo.txt"),
            numbered(80, &[(42, "// TODO: here"), (60, "// TODO: and here")]),
        )
        .unwrap();
        fs::write(dir.join("none.txt"), numbered(30, &[])).unwrap();
        fs::write(dir.join("notes:12"), numbered(30, &[])).unwrap();
        Scratch(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }

    /// The viewer started with `args`, once its first frame is up.
    fn view(&self, session: &str, args: &[&str]) -> Harness {
        let quoted: Vec<String> = args.iter().map(|a| format!("'{a}'")).collect();
        let line = format!(
            "XDG_RUNTIME_DIR='{}' exec '{}' --no-query --session {session} {}",
            self.0.display(),
            codeless().display(),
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

    fn info(&self, session: &str) -> Value {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            let output = common::command(codeless())
                .args(["ctl", "--session", session, "view.info"])
                .env("XDG_RUNTIME_DIR", &self.0)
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
        self.info(session)["cursor"].as_u64().unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

fn piped(args: &[&str]) -> Output {
    common::command(codeless()).args(args).output().unwrap()
}

#[test]
fn plus_n_opens_with_the_cursor_on_line_n() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let harness = scratch.view("p1", &["+120", &file]);
    assert_eq!(scratch.cursor("p1"), 120);
    harness
        .wait_for(|s| s.contains("line 120"), TIMEOUT)
        .unwrap();
    quit(&harness);
}

#[test]
fn plus_n_after_the_file_is_the_same() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let harness = scratch.view("a1", &[&file, "+120"]);
    assert_eq!(scratch.cursor("a1"), 120);
    quit(&harness);
}

#[test]
fn plus_n_shows_what_opening_the_file_and_typing_n_g_shows() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let opened = scratch.view("s1", &["+120", &file]);
    let typed = scratch.view("s2", &[&file]);
    typed.send_keys("120G").unwrap();
    // Both screens are read at every poll: one read of either may catch
    // a frame half drawn.
    opened.wait_for(|s| s.contains("120/200"), TIMEOUT).unwrap();
    typed
        .wait_for(|s| s.rows() == opened.screen().rows(), TIMEOUT)
        .unwrap();
    quit(&opened);
    quit(&typed);
}

#[test]
fn file_line_col_opens_with_the_cursor_on_the_line() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let harness = scratch.view("c1", &[&format!("{file}:120:5")]);
    assert_eq!(scratch.cursor("c1"), 120);
    quit(&harness);
}

#[test]
fn file_line_opens_with_the_cursor_on_the_line() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let harness = scratch.view("c2", &[&format!("{file}:77")]);
    assert_eq!(scratch.cursor("c2"), 77);
    quit(&harness);
}

#[test]
fn a_file_named_with_a_colon_and_a_number_is_opened_as_that_file() {
    let scratch = Scratch::new();
    let harness = scratch.view("n1", &[&scratch.path("notes:12")]);
    assert_eq!(scratch.cursor("n1"), 1);
    quit(&harness);
}

#[test]
fn plus_slash_opens_at_the_first_match() {
    let scratch = Scratch::new();
    let file = scratch.path("todo.txt");
    let harness = scratch.view("r1", &["+/TODO", &file]);
    assert_eq!(scratch.cursor("r1"), 42);
    quit(&harness);
}

#[test]
fn plus_slash_is_a_regular_expression() {
    let scratch = Scratch::new();
    let file = scratch.path("todo.txt");
    let harness = scratch.view("r2", &["+/line 7[0-9]$", &file]);
    assert_eq!(scratch.cursor("r2"), 70);
    quit(&harness);
}

#[test]
fn plus_slash_with_no_match_opens_at_line_1_and_says_so() {
    let scratch = Scratch::new();
    let file = scratch.path("none.txt");
    let harness = scratch.view("m1", &["+/TODO", &file]);
    assert_eq!(scratch.cursor("m1"), 1);
    harness
        .wait_for(
            |s| s.rows().last().is_some_and(|r| r.contains("not found")),
            TIMEOUT,
        )
        .unwrap();
    quit(&harness);
}

#[test]
fn a_line_past_the_end_opens_on_the_last_line() {
    let scratch = Scratch::new();
    let file = scratch.path("fifty.txt");
    let harness = scratch.view("e1", &["+9999", &file]);
    assert_eq!(scratch.cursor("e1"), 50);
    quit(&harness);
}

#[test]
fn a_malformed_argument_is_a_usage_error_with_status_2() {
    let scratch = Scratch::new();
    let file = scratch.path("fifty.txt");
    let output = piped(&["+abc", &file]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("+abc: expected +LINE or +/PATTERN"));
}

#[test]
fn a_malformed_argument_is_a_usage_error_on_a_terminal_too() {
    let scratch = Scratch::new();
    let file = scratch.path("fifty.txt");
    let harness = Harness::spawn(
        codeless(),
        &["--no-socket", "+abc", &file],
        SIZE,
        Options::default(),
    )
    .unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 2);
    assert!(harness.screen().contains("expected +LINE or +/PATTERN"));
}

#[test]
fn an_invalid_regular_expression_is_a_usage_error_with_status_2() {
    let scratch = Scratch::new();
    let file = scratch.path("fifty.txt");
    let harness = Harness::spawn(
        codeless(),
        &["--no-socket", "+/(", &file],
        SIZE,
        Options::default(),
    )
    .unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 2);
    assert!(harness.screen().contains("(at byte"));
}

#[test]
fn without_a_terminal_the_position_is_accepted_and_ignored() {
    let scratch = Scratch::new();
    let file = scratch.path("todo.txt");
    let plain = piped(&[&file]);
    assert_eq!(plain.status.code(), Some(0));
    assert!(!plain.stdout.is_empty());
    for args in [
        vec!["+30".to_owned(), file.clone()],
        vec!["+/TODO".to_owned(), file.clone()],
        vec![format!("{file}:30:2")],
    ] {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = piped(&args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(output.stdout, plain.stdout, "{args:?}");
    }
}

#[test]
fn a_position_on_a_directory_is_ignored() {
    let scratch = Scratch::new();
    let dir = scratch.path("sub");
    let harness = scratch.view("d1", &["+5", &dir]);
    harness.wait_for(|s| s.contains("sub"), TIMEOUT).unwrap();
    quit(&harness);
}

/// Polls `view.info` until the cursor is on `line`.
fn wait_for_cursor(scratch: &Scratch, session: &str, line: u64) {
    let give_up = Instant::now() + TIMEOUT;
    while scratch.cursor(session) != line {
        assert!(
            Instant::now() < give_up,
            "the cursor never reached {line}, it is on {}",
            scratch.cursor(session)
        );
        std::thread::yield_now();
    }
}

#[test]
fn n_after_plus_slash_continues_the_pattern_and_capital_n_goes_back() {
    let scratch = Scratch::new();
    let file = scratch.path("todo.txt");
    let harness = scratch.view("s3", &["+/TODO", &file]);
    assert_eq!(scratch.cursor("s3"), 42);
    harness.send_keys("n").unwrap();
    wait_for_cursor(&scratch, "s3", 60);
    harness.send_keys("N").unwrap();
    wait_for_cursor(&scratch, "s3", 42);
    quit(&harness);
}

#[test]
fn plus_g_opens_on_the_last_line() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let harness = scratch.view("g1", &["+G", &file]);
    assert_eq!(scratch.cursor("g1"), 200);
    harness
        .wait_for(|s| s.contains("line 200"), TIMEOUT)
        .unwrap();
    quit(&harness);
}

#[test]
fn plus_g_after_the_file_is_the_same() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let harness = scratch.view("g2", &[&file, "+G"]);
    assert_eq!(scratch.cursor("g2"), 200);
    quit(&harness);
}

#[test]
fn plus_g_is_what_opening_the_file_and_typing_capital_g_gives() {
    let scratch = Scratch::new();
    let file = scratch.path("long.txt");
    let opened = scratch.view("g3", &["+G", &file]);
    let typed = scratch.view("g4", &[&file]);
    typed.send_keys("G").unwrap();
    opened.wait_for(|s| s.contains("200/200"), TIMEOUT).unwrap();
    typed
        .wait_for(|s| s.rows() == opened.screen().rows(), TIMEOUT)
        .unwrap();
    quit(&opened);
    quit(&typed);
}

#[test]
fn plus_g_on_a_directory_is_ignored() {
    let scratch = Scratch::new();
    let dir = scratch.path("sub");
    let harness = scratch.view("g5", &["+G", &dir]);
    harness.wait_for(|s| s.contains("sub"), TIMEOUT).unwrap();
    quit(&harness);
}

#[test]
fn plus_g_with_anything_else_is_a_usage_error_with_status_2() {
    let scratch = Scratch::new();
    let file = scratch.path("fifty.txt");
    for bad in ["+G1", "+g", "+GG"] {
        let output = piped(&[bad, &file]);
        assert_eq!(output.status.code(), Some(2), "{bad}");
        assert!(output.stdout.is_empty(), "{bad}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("expected +LINE or +/PATTERN"),
            "{bad}"
        );
    }
}

#[test]
fn without_a_terminal_plus_g_is_accepted_and_ignored() {
    let scratch = Scratch::new();
    let file = scratch.path("todo.txt");
    let plain = piped(&[&file]);
    let output = piped(&["+G", &file]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, plain.stdout);
}
