//! What a hook and a user command print for a large file does in the viewer
//! what it does for a small one: `view.goto` finds the headings, for it runs
//! when the file is parsed, and keys are answered meanwhile (release 5,
//! programs-wait-for-a-large-file).
#![cfg(unix)]

mod large_file_common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use large_file_common::*;
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const THIRD: &str = "view.goto target=heading direction=next count=3";

/// As [`markdown`], but a little less than is parsed beside the loop.
fn almost_large() -> String {
    let mut text = markdown();
    text.truncate(256 * 1024 - 1);
    text
}

/// A project with `text` as `a.md` and a configuration whose table `table`
/// names a program that prints `lines`; the file and the configuration.
fn printing(
    table: &str,
    text: &str,
    lines: impl Fn(&Path) -> String,
) -> (TempDir, PathBuf, PathBuf) {
    let (tmp, path) = project("a.md", text);
    let program = tmp.path().join("print");
    let script = format!("#!/bin/sh\ncat <<'END'\n{}\nEND\n", lines(&path));
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = tmp.path().join("config.toml");
    let fields = format!("run = \"{}\"\nstdout = \"commands\"", program.display());
    std::fs::write(&config, format!("[{table}]\n{fields}\n")).unwrap();
    (tmp, path, config)
}

/// The path and the line of the reader.
fn place(view: &mut EventLoop) -> (Value, Value) {
    let mut location = ok(view, "session.info", json!({}))["location"].take();
    (location["path"].take(), location["pos"]["line"].take())
}

/// Turns the loop until the job of `command` has ended.
fn ended(view: &mut EventLoop, command: &str) {
    while jobs(view, command)
        .iter()
        .all(|(_, state)| *state == State::Running)
    {
        view.turn().unwrap();
    }
}

/// The place of the fourth heading of `text`, in `path`.
fn third_heading(path: &Path, text: &str) -> (Value, Value) {
    let line = text.lines().position(|line| line == "## Part 3").unwrap() + 1;
    (json!(path), json!(line))
}

#[test]
fn a_hook_on_an_opening_jumps_among_the_headings() {
    for text in [markdown(), almost_large()] {
        let (_tmp, path, config) = printing("hooks.\"doc.opened\"", &text, |_| THIRD.to_owned());
        let (mut view, held) = held_with(&config, &path, WIDE, Glyphs::Unicode);
        release(&mut view, &held);
        ended(&mut view, "hook:doc.opened");
        assert_eq!(place(&mut view), third_heading(&path, &text));
    }
}

#[test]
fn a_user_command_opens_the_file_and_jumps_among_its_headings_and_keys_go_on() {
    for (text, is_large) in [(markdown(), true), (almost_large(), false)] {
        let (_tmp, path, config) = printing("commands.x", &text, |path| {
            format!("nav.goto path='{}'\n{THIRD}", path.display())
        });
        let other = path.with_file_name("other.md");
        let (mut view, held) = held_with(&config, &other, WIDE, Glyphs::Unicode);
        ok(&mut view, "user.x", json!({}));
        // Asked without a turn: the one that opens it may be the last event.
        let opened = |view: &mut EventLoop| {
            let location = view.session_mut().current_location();
            location.is_some_and(|location| Path::new(&location.path) == path)
        };
        while !opened(&mut view) {
            view.turn().unwrap();
        }
        if is_large {
            assert_eq!(place(&mut view), (json!(path), json!(1)));
            keys(&mut view, &["j", "j"]);
            assert_eq!(place(&mut view), (json!(path), json!(3)));
            assert!(status(&mut view).contains(WORD));
            let states = jobs(&mut view, "user.x");
            assert!(matches!(states[..], [(_, State::Running)]), "{states:?}");
        }
        release(&mut view, &held);
        ended(&mut view, "user.x");
        assert_eq!(place(&mut view), third_heading(&path, &text));
    }
}
