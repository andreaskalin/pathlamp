//! A selection is sent to a pane without the byte order mark its file starts
//! with. The panes are the stubs of `view_send_common`; what is copied is in
//! `first_line_copied.rs`.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;
mod view_send_common;

use serde_json::json;
use view_send_common::*;

#[test]
fn a_pane_is_sent_the_first_lines_without_the_mark() {
    isolated("a_pane_is_sent_the_first_lines_without_the_mark", |s| {
        let mut v = s.viewer_on("doc.txt", "\u{feff}one\ntwo\nthree\n", "vi", "");
        v.pair(&s, "zellij", "terminal_4");
        v.set_selection(0, 11);
        v.send();
        let sent = v.sent(&s, 1);
        assert_eq!(sent, [paste("terminal_4", &refactor("one\ntwo\n", 1))]);
    });
}

#[test]
fn a_selection_of_nothing_but_the_mark_is_not_sent() {
    isolated("a_selection_of_nothing_but_the_mark_is_not_sent", |s| {
        let mut v = s.viewer_on("doc.txt", "\u{feff}", "vi", "");
        v.pair(&s, "zellij", "terminal_4");
        v.ok("sel.start", json!({"mode": "line"}));
        let error = match v.dispatch("view.send", json!({})) {
            Ok(sent) => panic!("it was sent: {sent}"),
            Err(error) => error,
        };
        assert_eq!(error["data"]["kind"], "sel.none", "{error}");
        v.settle();
        assert_eq!(s.sent(), []);
    });
}
