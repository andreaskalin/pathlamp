//! Review fixes of the record view's row step: the contexts it puts on
//! the key stack, and the places it steps rows or falls back.

mod mouse_common;

use codeless_tui::{EventLoop, Size};
use mouse_common::*;
use serde_json::{Value, json};

const TEXT: &str = "# Title\n\nsome text\n";

fn feed(view: &mut EventLoop, keys: &str) -> Value {
    ok(view, "keys.feed", json!({"keys": keys}))
}

fn dispatched(fed: &Value) -> Vec<String> {
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_record_view_in_the_help_keeps_the_helps_own_keys() {
    let (mut view, _tmp) = viewing_file(
        "t.md",
        TEXT,
        Size {
            width: 100,
            height: 40,
        },
        false,
    );
    feed(&mut view, "g");
    feed(&mut view, "?");
    // A table row of the key sheet: go there, turn the record view on.
    let rows = screen(&mut view);
    let at = rows
        .iter()
        .position(|l| l.contains('│'))
        .expect("a table row in the help");
    let line = ok(&mut view, "view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap();
    let top = top(&mut view) as usize;
    let _ = line;
    let row = at.saturating_sub(1) + top;
    ok(&mut view, "view.cursor", json!({"line": row + 1}));
    let on = feed(&mut view, "x");
    assert_eq!(dispatched(&on), ["view.record"], "{on}");
    feed(&mut view, "g");
    let back = feed(&mut view, "?");
    assert_eq!(dispatched(&back), ["nav.back"], "g ? of the help context");
}
