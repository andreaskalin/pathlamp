//! `view.send`, the command behind the send key, on the virtual client
//! (release 5, send-key; the row `view.send` of
//! `docs/command-signatures.md`). The fakes and the isolation are in
//! `view_send_common`.
//!
//! What depends on time assumes that a call is dropped when it comes
//! less than a second after the one before it. Where a busy machine may
//! have let a second pass, the test excuses itself and asserts less.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;
mod view_send_common;


use prompt_keeps_selection_common::{LINES, TEXT};
use serde_json::{Value, json};
use view_send_common::*;

/// What [`Viewer::select`] renders to.
fn text() -> String {
    refactor(LINES, 1)
}

/// The job's handle of a send, to zellij.
fn assert_handle(result: &Value) {
    assert!(result["job"].is_string(), "{result}");
    assert_eq!(result["target"], "zellij", "{result}");
}

// With a pane paired it sends at once.

#[test]
fn with_a_pane_paired_it_pastes_there_at_once_and_opens_no_list() {
    isolated(
        "with_a_pane_paired_it_pastes_there_at_once_and_opens_no_list",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.select();
            let result = v.send();
            assert_handle(&result);
            v.wait("sent to terminal_4 (claude)");
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
            assert!(!v.list_is_open(), "{}", v.all());
        },
    );
}

#[test]
fn a_call_more_than_a_second_later_sends_the_selection_of_then() {
    isolated(
        "a_call_more_than_a_second_later_sends_the_selection_of_then",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.select();
            v.send();
            v.wait("sent to terminal_4");
            std::thread::sleep(APART);
            v.set_selection(10, 13);
            assert_handle(&v.send());
            assert_eq!(
                v.sent(&s, 2),
                [
                    paste("terminal_4", &text()),
                    paste("terminal_4", &refactor("bra", 2)),
                ]
            );
        },
    );
}

#[test]
fn template_names_the_template_and_without_it_the_last_used_holds() {
    isolated(
        "template_names_the_template_and_without_it_the_last_used_holds",
        |s| {
            let config = "[send.templates.bare]\ntext = \"<{selection}>\"\n";
            let mut v = s.viewer_with("vi", config);
            v.pair(&s, "zellij", "terminal_4");
            v.set_selection(0, 3);
            v.ok("view.send", json!({"template": "bare"}));
            v.wait("sent to terminal_4");
            std::thread::sleep(APART);
            v.send();
            assert_eq!(
                v.sent(&s, 2),
                [paste("terminal_4", "<alp>"), paste("terminal_4", "<alp>")]
            );
        },
    );
}

#[test]
fn a_wezterm_pane_set_by_hand_is_paired_too() {
    isolated("a_wezterm_pane_set_by_hand_is_paired_too", |s| {
        let mut v = s.viewer();
        v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "7"}));
        v.select();
        let result = v.send();
        assert!(result["job"].is_string(), "{result}");
        assert_eq!(result["target"], "wezterm", "{result}");
        v.wait("sent to 7");
        assert_eq!(v.sent(&s, 1), [wezterm_paste("7", &text())]);
        assert_eq!(s.calls().len(), 1, "no list is read: {:?}", s.calls());
        assert!(!v.list_is_open(), "{}", v.all());
    });
}

#[test]
fn a_kitty_window_set_by_hand_gets_the_text_outside_a_multiplexer() {
    isolated_in(
        Mux::Neither,
        "a_kitty_window_set_by_hand_gets_the_text_outside_a_multiplexer",
        |s| {
            let mut v = s.viewer_with("vi", "[send.kitty]\nto = \"unix:/nowhere\"\n");
            v.ok("user.send_pane", json!({"tool": "kitty", "pane": "id:4"}));
            v.select();
            let result = v.send();
            assert_eq!(result["target"], "kitty", "{result}");
            v.wait("sent to id:4");
            let sent = v.sent(&s, 1);
            assert_eq!(sent.len(), 1, "{sent:?}");
            assert_eq!(
                sent[0].argv,
                [
                    "kitten",
                    "@",
                    "--to",
                    "unix:/nowhere",
                    "send-text",
                    "--match",
                    "id:4",
                    "--bracketed-paste",
                    "enable",
                    "--stdin"
                ]
            );
            assert_eq!(sent[0].input, text());
        },
    );
}

#[test]
fn whole_lines_of_a_cr_lf_file_are_sent_with_one_blank_line_before_the_place() {
    isolated(
        "whole_lines_of_a_cr_lf_file_are_sent_with_one_blank_line_before_the_place",
        |s| {
            let text_of_file = TEXT.replace('\n', "\r\n");
            let mut v = s.viewer_on("doc.txt", &text_of_file, "vi", "");
            v.pair(&s, "zellij", "terminal_4");
            v.ok(
                "sel.set",
                json!({"range": {
                    "start": {"line": 1, "col": 1},
                    "end": {"line": 3, "col": 1},
                }}),
            );
            v.send();
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
        },
    );
}

#[test]
fn a_selection_of_only_line_feeds_is_sent_with_one_of_them_left_out() {
    isolated(
        "a_selection_of_only_line_feeds_is_sent_with_one_of_them_left_out",
        |s| {
            let mut v = s.viewer_on("doc.txt", "alpha\n\n\nbravo\n", "vi", "");
            v.pair(&s, "zellij", "terminal_4");
            v.set_selection(6, 8);
            v.send();
            assert_eq!(
                v.sent(&s, 1),
                [paste("terminal_4", "Refactor this code:\n\n\n\n\ndoc.txt:2")]
            );
        },
    );
}
