//! Shared by the tests of the focus going to a pane and back after a
//! search (panes-keep-match, release 2): the document, the ways to leave
//! it and to return, and what a test compares.
//!
//! A way is a list of steps: a key (`key:esc`), a command with its
//! parameters, or a click.
#![allow(dead_code)]

use crate::mouse_select_common::*;
use crate::resize_match_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

/// The match the reader stands on: the second of the three on one line.
pub const ON: usize = 2;

/// `word` once near the top, and three times on one line of the last
/// page, between two headings. No match starts its line.
pub fn document() -> String {
    let filler = "Some filler text.\n\n".repeat(12);
    format!(
        "# Title\n\n## One\n\nan early word here\n\n{filler}## Two\n\n\
         alpha word beta word gamma word delta\n\n## Three\n\nlast\n"
    )
}

#[derive(Clone, Copy, Debug)]
pub enum Step {
    Key(&'static str),
    Command(&'static str, &'static str),
    /// On the first line of the screen that shows this text.
    Click(&'static str),
    /// On the second row of the pane on the left: its first entry.
    ClickEntry,
}

pub use Step::{Click, ClickEntry, Command, Key};

pub fn step(view: &mut EventLoop, step: Step) {
    match step {
        Key(name) => key(view, name),
        Command(method, params) => {
            ok(view, method, serde_json::from_str(params).unwrap());
        }
        Click(text) => {
            let (col, row) = cell_of(view, text, 0);
            click(view, col, row);
        }
        ClickEntry => click(view, 3, 3),
    }
}

/// A name for the way, the steps that give a pane the focus, and those
/// that take it back.
pub type Way = (&'static str, &'static [Step], &'static [Step]);

/// The screen without the status line, with every pane closed.
pub fn text_shown(view: &mut EventLoop) -> Vec<String> {
    for name in ["toc", "dir", "history", "results"] {
        ok(view, "pane.close", json!({ "name": name }));
    }
    let mut lines = screen(view);
    lines.pop();
    lines
}

/// On match [`ON`] of [`document`], saved as `a.md`.
pub fn standing(cursor_mode: bool) -> (EventLoop, TempDir) {
    on_match(&document(), "a.md", cursor_mode, ON)
}

/// Where the session has the file while the focus is on a pane: its
/// location, or for the directory pane, which is a jump, that of the
/// last history entry of the file left.
pub fn offset_of_the_file(view: &mut EventLoop) -> usize {
    if focus(view) != "dir" {
        return offset(view);
    }
    let history = ok(view, "nav.history", json!({}));
    let entries = history["entries"].as_array().unwrap();
    let index = usize::try_from(history["index"].as_u64().unwrap()).unwrap();
    let left = entries[..index]
        .iter()
        .map(|entry| &entry["location"])
        .rfind(|location| location["path"].as_str().unwrap().ends_with("a.md"))
        .expect("the file left");
    usize::try_from(left["pos"]["offset"].as_u64().unwrap()).unwrap()
}

/// For every way: the session has the match while the pane has the focus
/// and when the document has it again, `n` and `N` then go on from it,
/// and the document shows what it showed. All that differs is reported.
#[track_caller]
pub fn assert_the_match_is_kept(cursor_mode: bool, ways: &[Way]) {
    let text = document();
    let at = |n| match_at(&text, n);
    let mut different = Vec::new();
    for &(name, leave, back) in ways {
        for (then, wanted) in [(None, ON), (Some("n"), ON + 1), (Some("N"), ON - 1)] {
            let (mut view, _dir) = standing(cursor_mode);
            let shown = text_shown(&mut view);
            for &s in leave {
                step(&mut view, s);
            }
            assert_ne!(focus(&mut view), "document", "the fixture: {name}");
            let focused = offset_of_the_file(&mut view);
            for &s in back {
                step(&mut view, s);
            }
            assert_eq!(focus(&mut view), "document", "the fixture: {name}");
            if let Some(then) = then {
                key(&mut view, then);
                let got = offset(&mut view);
                if got != at(wanted) {
                    different.push(format!("{name}, {then}: {got}, not {}", at(wanted)));
                }
                continue;
            }
            if focused != at(ON) {
                different.push(format!("{name}, focused: {focused}, not {}", at(ON)));
            }
            let got = offset(&mut view);
            if got != at(ON) {
                different.push(format!("{name}, back: {got}, not {}", at(ON)));
            }
            let now = text_shown(&mut view);
            if now != shown {
                different.push(format!("{name}, screen: {now:#?}, not {shown:#?}"));
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

/// The file gets two more lines at its top while a pane has the focus,
/// and then the document has it again: the match, where it is now.
#[track_caller]
pub fn assert_a_reload_keeps_the_match(cursor_mode: bool, panes: &[&str]) {
    let added = "new first line\n\n";
    let text = format!("{added}{}", document());
    let wanted = match_at(&text, ON);
    let mut different = Vec::new();
    for pane in panes {
        let (mut view, dir) = standing(cursor_mode);
        ok(&mut view, "pane.open", json!({ "name": pane }));
        let path = dir.path().join("a.md");
        std::fs::write(&path, &text).unwrap();
        ok(&mut view, "doc.reload", json!({ "path": path }));
        ok(&mut view, "pane.close", json!({ "name": pane }));
        let got = offset(&mut view);
        if got != wanted {
            different.push(format!("{pane}: {got}, not {wanted}"));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}
