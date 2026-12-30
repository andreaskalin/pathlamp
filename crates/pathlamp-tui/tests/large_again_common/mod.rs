//! What the viewer's tests of a large file that is read again share
//! (release 5, large-file-read-again): a viewer on a parsed file, whose
//! `doc.read` jobs wait at a gate.
#![allow(dead_code, unused_imports)]

#[path = "../large_file_common/mod.rs"]
mod large_file_common;

use std::path::Path;

pub use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Event, EventLoop};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A viewer on the parsed file at `path`, its rows and colours made.
pub fn reading_again(path: &Path) -> (EventLoop, Held) {
    let (mut view, held) = parsed(path, WIDE, Glyphs::Unicode);
    quiet(&mut view);
    (view, held)
}

/// The watcher's reload: a command that nobody waits for.
pub fn watcher_reloads(view: &mut EventLoop, path: &Path) {
    view.sender()
        .send(Event::Command {
            method: "doc.reload".into(),
            params: json!({ "path": path }),
            reply: None,
        })
        .unwrap();
    view.turn().unwrap();
}

/// Writes `text` to the file, and the watcher reloads it.
pub fn changes(view: &mut EventLoop, path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    watcher_reloads(view, path);
}

/// The rows of the document, without the status line.
pub fn body(view: &mut EventLoop) -> Vec<String> {
    let mut rows = rows(view);
    rows.pop();
    rows
}

/// The status line has `reading…`, and does not say that the file was
/// reloaded.
#[track_caller]
pub fn is_reading(view: &mut EventLoop) {
    let row = status(view);
    assert!(row.contains(WORD), "no {WORD:?}: {row:?}");
    assert!(!row.contains("reloaded"), "too early: {row:?}");
}

/// The status line has no `reading…`, and `reloaded` if it `says`.
#[track_caller]
pub fn has_read(view: &mut EventLoop, says: bool) {
    let row = status(view);
    assert!(!row.contains("reading"), "{row:?}");
    assert_eq!(row.contains("reloaded"), says, "{row:?}");
}

/// The answer to `method`, or the kind of its error.
pub fn asked(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = std::sync::mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        match answer.try_recv() {
            Ok(Ok(value)) => return value,
            Ok(Err(error)) => return json!(error.kind()),
            Err(_) => {}
        }
    }
}
