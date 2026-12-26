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

// With none paired it opens the list.

#[test]
fn with_nothing_paired_it_opens_the_list_and_the_pick_pairs_and_sends() {
    isolated(
        "with_nothing_paired_it_opens_the_list_and_the_pick_pairs_and_sends",
        |s| {
            let mut v = s.viewer();
            v.select();
            let result = v.send();
            assert!(is_nothing(&result), "{result}");
            v.listed();
            v.settle();
            assert_eq!(s.sent(), [], "nothing is pasted before a pick");
            assert_eq!(v.paired("zellij"), Value::Null);
            v.key("enter");
            v.wait("sent to terminal_2 (claude --resume)");
            assert_eq!(v.sent(&s, 1), [paste("terminal_2", &text())]);
            assert_eq!(v.paired("zellij"), "terminal_2");
            assert!(!v.list_is_open(), "{}", v.all());
            // From now on at once.
            std::thread::sleep(APART);
            assert_handle(&v.send());
            assert_eq!(v.sent(&s, 2)[1], paste("terminal_2", &text()));
            assert!(!v.list_is_open(), "{}", v.all());
        },
    );
}

#[test]
fn the_list_it_opens_sends_with_the_template_named() {
    isolated("the_list_it_opens_sends_with_the_template_named", |s| {
        let config = "[send.templates.bare]\ntext = \"<{selection}>\"\n";
        let mut v = s.viewer_with("vi", config);
        v.set_selection(0, 3);
        v.ok("view.send", json!({"template": "bare"}));
        v.listed();
        v.key("enter");
        v.wait("sent to terminal_2");
        assert_eq!(v.sent(&s, 1), [paste("terminal_2", "<alp>")]);
    });
}

#[test]
fn outside_a_multiplexer_with_nothing_paired_it_is_send_no_pane_list() {
    isolated_in(
        Mux::Neither,
        "outside_a_multiplexer_with_nothing_paired_it_is_send_no_pane_list",
        |s| {
            let mut v = s.viewer();
            v.select();
            let error = v.dispatch("view.send", json!({})).unwrap_err();
            assert_eq!(error["code"], 1001, "{error}");
            assert_eq!(error["data"]["kind"], "send.no_pane_list", "{error}");
            v.settle();
            assert!(!v.list_is_open(), "{}", v.all());
            assert_eq!(s.calls(), []);
        },
    );
}

#[test]
fn in_tmux_it_lists_then_sends_at_once_and_lists_again_for_a_pane_that_is_gone() {
    isolated_in(
        Mux::Tmux,
        "in_tmux_it_lists_then_sends_at_once_and_lists_again_for_a_pane_that_is_gone",
        |s| {
            s.tmux_panes(&[
                ("%1", "pathlamp", "/srv/own"),
                ("%2", "claude", "/srv/sub"),
                ("%4", "bash", "/srv/tools"),
            ]);
            let mut v = s.viewer();
            v.select();
            assert!(is_nothing(&v.send()));
            v.listed();
            assert_eq!(s.sent(), []);
            v.key("enter");
            v.wait("sent to %2 (claude)");
            let sent = v.sent(&s, 2);
            assert_tmux_paste(&sent, "%2", &text());
            std::thread::sleep(APART);
            s.clear_calls();
            let result = v.send();
            assert_eq!(result["target"], "tmux", "{result}");
            let sent = v.sent(&s, 2);
            assert_tmux_paste(&sent, "%2", &text());
            assert!(!v.list_is_open(), "{}", v.all());

            std::thread::sleep(APART);
            s.clear_calls();
            s.tmux_panes(&[
                ("%1", "pathlamp", "/srv/own"),
                ("%4", "bash", "/srv/tools"),
            ]);
            v.send();
            v.listed();
            v.wait("%2 is no pane");
            v.settle();
            assert_eq!(s.sent(), [], "nothing is pasted before a new pick");
        },
    );
}

/// The two calls of a send to tmux: the text into a buffer, then the
/// buffer pasted into `pane` as a bracketed paste.
fn assert_tmux_paste(sent: &[Seen], pane: &str, text: &str) {
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0].argv[1], "load-buffer", "{sent:?}");
    assert_eq!(sent[0].input, text);
    assert_eq!(sent[1].argv[1], "paste-buffer", "{sent:?}");
    assert!(sent[1].argv.iter().any(|a| a == "-p"), "{sent:?}");
    assert!(
        sent[1].argv.windows(2).any(|w| w == ["-t", pane]),
        "{sent:?}"
    );
}
