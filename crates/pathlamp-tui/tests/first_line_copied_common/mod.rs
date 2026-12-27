//! Shared by the tests of copying the first line of a file that starts with
//! a byte order mark: a viewer on such a file, and what is copied of it.
//!
//! A test program that uses it has `mouse_common` and `mouse_select_common`
//! at its root.
#![allow(dead_code)]

use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

use crate::mouse_select_common::*;

pub const MARK: &str = "\u{feff}";

/// A viewer on `text` saved as `name`, at the top, all of it on the screen.
pub fn opened(name: &str, written: bool, text: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = selecting_wide(text, name);
    if written {
        ok(&mut view, "view.format", json!({"enabled": false}));
    }
    (view, tmp)
}

/// The text of the selection, which `sel.get` tells and `sel.yank` copies.
#[track_caller]
pub fn taken(view: &mut EventLoop) -> String {
    let told = selected(view).expect("a selection");
    let sent = ok(view, "sel.yank", json!({"target": "selection"}));
    assert_eq!(copied().last(), Some(&told), "sel.yank copies what is told");
    assert_eq!(sent["bytes"], told.len(), "{told:?}");
    told
}
