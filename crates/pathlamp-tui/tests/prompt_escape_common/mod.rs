//! Shared by the tests of Escape from a prompt after a reload
//! (typed-place-after-resize, release 2): the place it gives back is the
//! one the same reload leaves without a prompt.
#![allow(dead_code)]

use crate::column_motions_common::{column_on, num, place, report};
use crate::mouse_select_common::*;
use crate::reload_while_typing_common::reload;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The prompts that give a held place back.
pub const WAYS: [&str; 3] = ["command", "files", "headings"];

/// The cursor's row and the top row of the screen in the whole layout, and
/// the session's place.
#[derive(Debug, PartialEq)]
pub struct Place {
    pub row: usize,
    pub top: u64,
    pub session: Value,
}

pub fn shown(view: &mut EventLoop) -> Place {
    let row = num(&report(view), "index");
    let session = ok(view, "session.info", json!({}))["location"]["pos"].clone();
    Place {
        row,
        top: top(view),
        session,
    }
}

/// A text, and where the cursor is in it, in the cursor mode.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub name: &'a str,
    pub text: &'a str,
    pub at: (usize, usize),
}

impl Reader<'_> {
    pub fn viewer(self) -> (EventLoop, TempDir) {
        let (mut view, tmp) = selecting(self.text, self.name, 60, 14);
        column_on(&mut view);
        place(&mut view, self.at.0, self.at.1);
        (view, tmp)
    }

    /// Before the reloads to `texts`, and after them, without a prompt.
    pub fn reloaded(self, texts: &[&str]) -> (Place, Place) {
        let (mut view, _tmp) = self.viewer();
        let before = shown(&mut view);
        for text in texts {
            reload(&mut view, text);
        }
        (before, shown(&mut view))
    }

    /// After the prompt `way` was opened, the text reloaded to `new`, and
    /// Escape.
    pub fn escaped(self, way: &str, new: &str) -> Place {
        let (mut view, _tmp) = self.viewer();
        ok(&mut view, "prompt.open", json!({ "kind": way }));
        reload(&mut view, new);
        key(&mut view, "esc");
        shown(&mut view)
    }
}

/// Line 3 is `word100` to `word179`, eight characters each with the space:
/// eleven rows of 60 columns.
pub fn long_line() -> String {
    let words: Vec<String> = (100..180).map(|n| format!("word{n}")).collect();
    let more = "more\n".repeat(30);
    format!("top\nsecond\n{}\nend\n{more}", words.join(" "))
}

/// [`long_line`] with two rows and a little more put in after `word105`.
pub fn longer_line() -> String {
    let added = "added text here ".repeat(8);
    long_line().replacen("word105 ", &format!("word105 {added}"), 1)
}

/// The cursor in the long line's seventh row.
pub const IN_LONG_LINE: (usize, usize) = (3, 401);
