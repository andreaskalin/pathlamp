//! What a finished user command or hook says in the status line
//! (ext 1, `status-line`): the result's `status`, a nonzero exit with
//! the first line of stderr, stderr alone, failed `commands` lines, a
//! timeout; the text is program output and is drawn cleaned.
//!
//! The viewer is 100 columns by 10 rows on the virtual client. Each
//! fixture is a `#!/bin/sh` program declared as `user.x`; the loop is
//! turned until `user.finished` has been published, with no sleeps.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};

use codeless_core::Session;
use codeless_core::command::Event as Published;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 100,
    height: 10,
};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

struct Fixture {
    view: EventLoop,
    finished: Receiver<Published>,
    dir: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A viewer on a document, with `user.x` declared with `fields` as a
/// program running `body`.
fn fixture(fields: &str, body: &str) -> Fixture {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-uos-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let dir = fs::canonicalize(dir).unwrap();
    let program = dir.join("x");
    fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        dir.join("config.toml"),
        format!("[commands.x]\nrun = \"{}\"\n{fields}\n", program.display()),
    )
    .unwrap();
    let document = dir.join("doc.md");
    let text: String = (1..=20).map(|n| format!("line {n}\n\n")).collect();
    fs::write(&document, text).unwrap();
    let mut session = Session::with_config(
        &[codeless_tui::register],
        load(ConfigSpec {
            file: Some(dir.join("config.toml")),
            ..ConfigSpec::default()
        }),
    );
    session.set_cache_dir(None);
    assert_eq!(session.config_issues(), []);
    let finished = session.registry().bus().subscribe("user.finished");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(document.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.view_mut().set_path(Some("story.md".to_owned()));
    view.draw().unwrap();
    Fixture {
        view,
        finished,
        dir,
    }
}

impl Fixture {
    fn ok(&mut self, method: &str, params: Value) -> Value {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
            }
        }
    }

    /// Starts `user.x` and turns the loop until it has finished.
    fn run(&mut self) {
        self.ok("user.x", json!({}));
        while self.finished.try_recv().is_err() {
            self.view.turn().unwrap();
        }
    }

    /// A key as the terminal delivers it, and the turn that runs it.
    fn key(&mut self, notation: &str) {
        self.view
            .sender()
            .send(Event::Key(codeless_keymap::parse(notation).unwrap()))
            .unwrap();
        self.view.turn().unwrap();
    }

    fn status(&mut self) -> String {
        let lines = self.ok("view.render", json!({}));
        let lines: Vec<String> = serde_json::from_value(lines["lines"].clone()).unwrap();
        lines.last().unwrap().clone()
    }
}

#[test]
fn a_status_command_shows_its_trimmed_stdout_and_the_next_key_clears_it() {
    let mut f = fixture("stdout = \"status\"", "printf '  128 words\\n\\n'");
    f.run();
    assert!(f.status().contains("128 words"), "{}", f.status());
    f.key("j");
    assert!(!f.status().contains("128 words"), "{}", f.status());
}

#[test]
fn a_nonzero_exit_shows_the_code_and_the_first_line_of_stderr() {
    let mut f = fixture("", "echo 'no such file' >&2; echo 'second' >&2; exit 1");
    f.run();
    let row = f.status();
    assert!(row.contains("user.x: exit 1: no such file"), "{row}");
    assert!(!row.contains("second"), "{row}");
}

#[test]
fn a_nonzero_exit_without_stderr_shows_the_code_alone() {
    let mut f = fixture("", "exit 3");
    f.run();
    let row = f.status();
    assert!(row.contains("user.x: exit 3"), "{row}");
}

#[test]
fn stderr_of_a_command_that_exited_zero_is_shown_alone() {
    let mut f = fixture("", "echo 'be careful' >&2");
    f.run();
    let row = f.status();
    assert!(row.contains("be careful"), "{row}");
    assert!(!row.contains("user.x"), "{row}");
}

#[test]
fn a_command_that_said_nothing_shows_nothing_new() {
    let mut f = fixture("", "exit 0");
    let before = f.status();
    f.run();
    assert_eq!(f.status(), before);
}

#[test]
fn a_commands_result_with_a_failed_line_shows_how_many_and_the_first_message() {
    let mut f = fixture(
        "stdout = \"commands\"",
        "printf '%s\\n' 'this is not a command'",
    );
    f.run();
    let row = f.status();
    assert!(row.contains("user.x: 1 line failed: "), "{row}");
    let after = row.split("1 line failed: ").nth(1).unwrap();
    assert!(
        after
            .trim_start()
            .chars()
            .next()
            .is_some_and(char::is_alphabetic),
        "{row}"
    );
}

#[test]
fn several_failed_lines_are_counted() {
    let mut f = fixture(
        "stdout = \"commands\"",
        "printf '%s\\n' 'nope one' 'nope two'",
    );
    f.run();
    assert!(
        f.status().contains("user.x: 2 lines failed: "),
        "{}",
        f.status()
    );
}

#[test]
fn a_commands_result_without_failures_shows_nothing_new() {
    let mut f = fixture("stdout = \"commands\"", "printf '%s\\n' 'view.info'");
    let before = f.status();
    f.run();
    assert_eq!(f.status(), before);
}

#[test]
fn an_escape_sequence_and_a_bidi_control_in_the_text_are_replaced() {
    let mut f = fixture(
        "stdout = \"status\"",
        "printf 'a\\033]0;owned\\007b\\342\\200\\256c\\n'",
    );
    f.run();
    let row = f.status();
    assert!(row.contains('\u{fffd}'), "{row}");
    assert!(
        row.chars()
            .all(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}')),
        "{row:?}"
    );
}

#[test]
fn a_multi_line_status_is_its_first_line() {
    let mut f = fixture("stdout = \"status\"", "printf 'first\\nsecond\\n'");
    f.run();
    let row = f.status();
    assert!(row.contains("first"), "{row}");
    assert!(!row.contains("second"), "{row}");
}

#[test]
fn a_timed_out_filter_shows_that_it_timed_out() {
    let mut f = fixture("mode = \"filter\"\ntimeout = \"200ms\"", "exec sleep 30");
    f.run();
    assert!(f.status().contains("user.x: timed out"), "{}", f.status());
}
