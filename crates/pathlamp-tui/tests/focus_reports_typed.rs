//! `ESC [ I` and `ESC [ O` are no keys, also split over two reads: nothing
//! of them reaches the document, the prompt or a half-typed key sequence.

mod click_ends_common;
mod mouse_common;

use click_ends_common::*;
use mouse_common::{key, screen};
use serde_json::json;

/// Both reports, whole and split at every place.
fn every_way(terminal: &mut Terminal) {
    for report in [FOCUS_IN, FOCUS_OUT] {
        terminal.read(report);
        for at in 1..report.len() {
            terminal.read(&report[..at]);
            terminal.read(&report[at..]);
        }
    }
}

#[test]
fn guard_focus_reports_change_nothing() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.select_lines();
    let before = terminal.marked();

    every_way(&mut terminal);

    assert_eq!(terminal.marked(), before);
}

#[test]
fn guard_focus_reports_are_not_typed_into_a_prompt() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    key(&mut terminal.view, "/");
    key(&mut terminal.view, "a");
    let before = screen(&mut terminal.view);

    every_way(&mut terminal);

    assert_eq!(screen(&mut terminal.view), before);
}

#[test]
fn guard_focus_reports_leave_a_half_typed_key_sequence() {
    let mut terminal = Terminal::new(TEXT, "doc.txt");
    terminal.ok("view.cursor", json!({ "line": 4 }));
    key(&mut terminal.view, "g");

    every_way(&mut terminal);
    key(&mut terminal.view, "g");

    assert_eq!(terminal.ok("view.cursor", json!({}))["line"], 1);
}
