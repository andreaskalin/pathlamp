//! Shared by the tests of the way back from the directory pane to a file
//! that something happened to meanwhile (panes-keep-match, release 2).
#![allow(dead_code)]

use crate::mouse_select_common::*;
use crate::resize_match_common::offset;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The line the reader leaves, and the name on it the cursor is on.
pub const LINE: usize = 20;
pub const NAME: &str = "twenty";

/// Thirty lines; [`NAME`] is once in it, not at the start of its line.
pub fn text() -> String {
    (1..=30)
        .map(|n| match n {
            LINE => format!("line {n} says {NAME} here\n"),
            _ => format!("line {n} has some more words\n"),
        })
        .collect()
}

/// The ways to take the focus back from the directory pane.
pub type Way = (&'static str, fn(&mut EventLoop));

pub const WAYS: [Way; 3] = [
    ("Esc", |view| key(view, "esc")),
    ("pane.close", |view| {
        let _ = dispatch(view, "pane.close", json!({ "name": "dir" }));
    }),
    ("pane.focus", |view| {
        let _ = dispatch(view, "pane.focus", json!({ "name": "document" }));
    }),
];

/// [`text`] as `a.txt`, left at [`NAME`] for the directory pane, from the
/// cursor mode or after it was turned off.
pub fn left(cursor_mode: bool) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(&text(), "a.txt", 60, 12);
    let at = text().find(NAME).expect("the name");
    let start = text()[..at].rfind('\n').expect("a line before") + 1;
    let col = at - start + 1;
    ok(
        &mut view,
        "view.cursor",
        json!({ "line": LINE, "col": col }),
    );
    if !cursor_mode {
        ok(&mut view, "view.column", json!({ "enabled": false }));
    }
    assert_eq!(offset(&mut view), at, "the fixture");
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    assert_eq!(focus(&mut view), "dir", "the fixture");
    (view, dir)
}

/// The line and the file the session is at.
fn place(view: &mut EventLoop) -> (Value, bool) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let in_file = location["path"].as_str().unwrap().ends_with("a.txt");
    (location["pos"]["line"].clone(), in_file)
}

/// The file is closed behind the pane and is `new` on disk: every way back
/// is to line [`LINE`] of it, for the session and on the screen, and so is
/// the entry of the history that was left. All that differs is reported.
#[track_caller]
pub fn assert_the_line_left_is_come_back_to(new: &str) {
    let mut different = Vec::new();
    for (name, back) in WAYS {
        for mode in [true, false] {
            let (mut view, dir) = left(mode);
            let path = dir.path().join("a.txt");
            ok(&mut view, "doc.close", json!({ "path": path }));
            std::fs::write(&path, new).unwrap();
            back(&mut view);
            let got = (focus(&mut view), place(&mut view), cursor(&mut view));
            let wanted = ("document".to_owned(), (json!(LINE), true), LINE as u64);
            if got != wanted {
                different.push(format!("{name}, mode {mode}: {got:?}, not {wanted:?}"));
                continue;
            }
            ok(&mut view, "nav.back", json!({}));
            ok(&mut view, "nav.back", json!({}));
            let entry = place(&mut view);
            if entry != wanted.1 {
                different.push(format!("{name}, mode {mode}, the entry left: {entry:?}"));
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}
