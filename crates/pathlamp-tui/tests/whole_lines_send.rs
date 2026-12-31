//! The send key after `V` in a narrow view sends the whole line (release 5,
//! send-takes-whole-lines; `docs/decisions.md`, P130). The panes are the
//! stubs of `view_send_common`; what `y` copies is in `whole_lines.rs`.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;
mod view_send_common;

use pathlamp_tui::{Event, Size};
use serde_json::json;
use view_send_common::*;

/// Four rows at 40 columns.
const LONG: &str = "one two three four five six seven eight nine ten eleven twelve \
thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty";

/// A viewer at 40 columns on [`LONG`], the second of three lines, with its
/// second row marked by `V`.
fn marked(s: &Scratch, config: &str) -> Viewer {
    let text = format!("first\n{LONG}\nthird\n");
    let mut v = s.viewer_on("doc.txt", &text, "vi", config);
    let size = Size {
        width: 40,
        height: 20,
    };
    v.view.sender().send(Event::Resize(size)).unwrap();
    v.view.turn().unwrap();
    v.ok("view.cursor", json!({ "index": 2 }));
    v.key("V");
    let row = v.ok("sel.get", json!({}))["text"].clone();
    let row = row.as_str().unwrap();
    assert!(LONG.contains(row) && row.len() <= 40, "a row: {row:?}");
    v
}

#[test]
fn the_send_key_pastes_the_whole_line() {
    isolated("the_send_key_pastes_the_whole_line", |s| {
        let mut v = marked(&s, "");
        v.pair(&s, "zellij", "terminal_4");
        v.key("S");
        let sent = v.sent(&s, 1);
        assert_eq!(sent, [paste("terminal_4", &refactor(LONG, 2))]);
    });
}

#[test]
fn the_send_key_pastes_the_whole_lines_of_several_rows() {
    isolated("the_send_key_pastes_the_whole_lines_of_several_rows", |s| {
        let mut v = marked(&s, "");
        v.pair(&s, "zellij", "terminal_4");
        // The long line's last rows and the line after it.
        for _ in 0..3 {
            v.key("j");
        }
        v.key("S");
        let sent = v.sent(&s, 1);
        let lines = format!("{LONG}\nthird");
        assert_eq!(sent, [paste("terminal_4", &refactor(&lines, 2))]);
    });
}

#[test]
fn the_send_key_pastes_the_whole_line_with_wrapping_off() {
    isolated(
        "the_send_key_pastes_the_whole_line_with_wrapping_off",
        |s| {
            let mut v = marked(&s, "");
            v.pair(&s, "zellij", "terminal_4");
            v.ok("sel.clear", json!({}));
            v.ok("view.column", json!({ "enabled": false }));
            v.ok("config.toggle", json!({ "name": "view.wrap" }));
            v.ok("view.cursor", json!({ "index": 1 }));
            v.key("V");
            v.key("S");
            let sent = v.sent(&s, 1);
            assert_eq!(sent, [paste("terminal_4", &refactor(LONG, 2))]);
        },
    );
}

#[test]
fn a_pick_in_the_list_of_panes_pastes_the_whole_line() {
    isolated("a_pick_in_the_list_of_panes_pastes_the_whole_line", |s| {
        let mut v = marked(&s, "");
        v.key("S");
        v.until("the list of panes", |v| v.all().contains("/srv/"));
        v.key("enter");
        let sent = v.sent(&s, 1);
        assert_eq!(sent, [paste("terminal_2", &refactor(LONG, 2))]);
    });
}

#[test]
fn a_declared_send_is_given_the_whole_line() {
    isolated("a_declared_send_is_given_the_whole_line", |s| {
        let config = "[commands.send]\nrun = \"declared\"\nstdin = \"selection\"\n";
        let mut v = marked(&s, config);
        v.key("S");
        let sent = v.sent(&s, 1);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].input, format!("{LONG}\n"));
    });
}
