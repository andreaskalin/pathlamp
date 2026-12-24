//! Shared by the tests of the end of the cursor mode (release 2,
//! cursor-mode-end-told).
#![allow(dead_code)]

use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::mouse_select_common::*;
use crate::prompt_keeps_column_common::run;

pub type Command = (&'static str, Value);

/// What is set up before the mode is turned on, and what ends it.
pub type Way = (Vec<Command>, Command);

const TEXT: &str = "# Head\n\nabc def ghi\nrow two\n\n## Sub\n\nend\n";

/// A viewer on a document with the column cursor on, after `before`.
pub fn in_the_mode(before: &[Command]) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(TEXT, "a.md", 80, 12);
    for command in before {
        run(&mut view, std::slice::from_ref(command), false);
    }
    ok(&mut view, "view.column", json!({ "enabled": true }));
    (view, dir)
}
