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

use std::time::Instant;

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
fn after_the_wheel_it_sends_what_is_marked_and_shows_its_end() {
    isolated(
        "after_the_wheel_it_sends_what_is_marked_and_shows_its_end",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.ok("view.resize", json!({"width": 80, "height": 4}));
            v.select();
            let ticks = json!({"unit": "line", "count": 3, "keep_selection": true});
            assert_eq!(v.ok("view.scroll", ticks)["line"], 4);
            v.send();
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
            // The selection ends on line 2, the first of the two rows.
            assert_eq!(v.ok("view.info", json!({}))["top"], 1);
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
                [paste(
                    "terminal_4",
                    "Refactor this code:\n\n\n\n\ndoc.txt:2"
                )]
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
            s.tmux_panes(&[("%1", "pathlamp", "/srv/own"), ("%4", "bash", "/srv/tools")]);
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

// A pane that is refused: nothing is pasted, and the list opens.

/// Pairs with `terminal_4`, sends while the list call waits, so that
/// `now` is what it lists, and lets `meanwhile` act before it answers.
fn refused(s: &Scratch, v: &mut Viewer, now: &[Value], meanwhile: impl FnOnce(&mut Viewer)) {
    v.pair(s, "zellij", "terminal_4");
    v.select();
    s.panes(now);
    s.hold();
    v.send();
    meanwhile(v);
    s.release();
}

fn gone() -> Vec<Value> {
    let mut left = panes();
    left.retain(|p| p["id"] != 4);
    left
}

fn changed() -> Vec<Value> {
    let mut now = panes();
    now[3] = pane(4, "/bin/bash", "/srv/proj");
    now
}

/// Writes the document anew, reads it again, and selects other text.
fn rewrite(s: &Scratch, v: &mut Viewer) {
    std::fs::write(s.path("doc.txt"), "changed one\nchanged two\nthree\n").unwrap();
    let document = v.document.clone();
    v.ok("doc.reload", json!({"path": document}));
    v.set_selection(24, 29);
}

/// The list is open with `reason` shown and nothing pasted; a pick in it
/// sends the text of the call.
fn assert_picks_again(s: &Scratch, v: &mut Viewer, reason: &str) {
    v.listed();
    v.wait(reason);
    v.settle();
    assert_eq!(s.sent(), [], "nothing is pasted before a new pick");
    // Typing selects the first row that matches.
    v.insert("sub");
    v.screen();
    v.key("enter");
    v.wait("sent to terminal_2");
    assert_eq!(v.sent(s, 1), [paste("terminal_2", &text())]);
    assert_eq!(v.paired("zellij"), "terminal_2");
}

#[test]
fn a_pane_that_is_gone_opens_the_list_with_the_reason_and_the_text_of_the_call() {
    isolated(
        "a_pane_that_is_gone_opens_the_list_with_the_reason_and_the_text_of_the_call",
        |s| {
            let mut v = s.viewer();
            refused(&s, &mut v, &gone(), |v| rewrite(&s, v));
            assert_picks_again(&s, &mut v, "terminal_4 is no pane");
        },
    );
}

#[test]
fn a_pane_that_runs_something_else_opens_the_list_with_the_reason() {
    isolated(
        "a_pane_that_runs_something_else_opens_the_list_with_the_reason",
        |s| {
            let mut v = s.viewer();
            refused(&s, &mut v, &changed(), |_| {});
            assert_picks_again(&s, &mut v, "now runs `/bin/bash`");
        },
    );
}

#[test]
fn with_another_prompt_open_at_the_refusal_the_reason_is_told_and_no_list_opens() {
    isolated(
        "with_another_prompt_open_at_the_refusal_the_reason_is_told_and_no_list_opens",
        |s| {
            let mut v = s.viewer();
            refused(&s, &mut v, &gone(), |v| {
                v.ok("prompt.open", json!({"kind": "command"}));
                v.insert("xyzzy");
            });
            v.wait("terminal_4 is no pane");
            v.settle();
            assert!(!v.list_is_open(), "{}", v.all());
            assert!(v.last().contains("xyzzy"), "{:?}", v.last());
            assert_eq!(s.sent(), []);
            assert_eq!(s.calls().len(), 1, "no second list: {:?}", s.calls());
            // Nor does it open when that prompt closes.
            v.key("esc");
            v.settle();
            assert!(!v.list_is_open(), "{}", v.all());
            assert_eq!(s.calls().len(), 1, "{:?}", s.calls());
        },
    );
}

// What is refused at once.

#[test]
fn with_nothing_selected_it_is_sel_none_paired_or_not_and_nothing_opens() {
    isolated(
        "with_nothing_selected_it_is_sel_none_paired_or_not_and_nothing_opens",
        |s| {
            for paired in [false, true] {
                let mut v = s.viewer();
                if paired {
                    v.pair(&s, "zellij", "terminal_4");
                }
                let error = v.dispatch("view.send", json!({})).unwrap_err();
                assert_eq!(error["code"], 1002, "paired {paired}: {error}");
                assert_eq!(error["data"]["kind"], "sel.none", "{error}");
                v.settle();
                assert!(!v.list_is_open(), "paired {paired}: {}", v.all());
                assert_eq!(s.calls(), [], "paired {paired}");
            }
        },
    );
}

#[test]
fn an_unknown_template_is_refused_paired_or_not_and_nothing_opens() {
    isolated(
        "an_unknown_template_is_refused_paired_or_not_and_nothing_opens",
        |s| {
            for paired in [false, true] {
                let mut v = s.viewer();
                if paired {
                    v.pair(&s, "zellij", "terminal_4");
                }
                v.select();
                let error = v
                    .dispatch("view.send", json!({"template": "nothing"}))
                    .unwrap_err();
                assert_eq!(error["data"]["kind"], "send.unknown_template", "{error}");
                v.settle();
                assert!(!v.list_is_open(), "paired {paired}: {}", v.all());
                assert_eq!(s.calls(), [], "paired {paired}");
            }
        },
    );
}

// A `[commands.send]` declaration replaces `user.send`.

#[test]
fn a_declared_send_is_run_instead_and_the_list_never_opens() {
    isolated(
        "a_declared_send_is_run_instead_and_the_list_never_opens",
        |s| {
            let mut v = s.viewer_with("vi", "[commands.send]\nrun = \"declared\"\n");
            v.select();
            let result = v.send();
            assert!(result["job"].is_string(), "{result}");
            let sent = v.sent(&s, 1);
            assert_eq!(sent.len(), 1, "{sent:?}");
            assert_eq!(sent[0].argv, ["declared"]);
            assert!(!v.list_is_open(), "{}", v.all());
            assert_eq!(s.calls().len(), 1, "no pane list: {:?}", s.calls());

            // Nor with a pane paired is anything pasted.
            std::thread::sleep(APART);
            v.pair(&s, "zellij", "terminal_4");
            v.send();
            let sent = v.sent(&s, 1);
            assert_eq!(sent.len(), 1, "{sent:?}");
            assert_eq!(sent[0].argv, ["declared"]);
        },
    );
}

// A call less than a second after the one before is dropped. `LATE` is
// under that second, and a gap measured from before the earlier call to
// after the later one is never shorter than the viewer saw it.

#[test]
fn a_call_within_a_second_of_the_one_before_is_dropped_and_answers_nothing() {
    isolated(
        "a_call_within_a_second_of_the_one_before_is_dropped_and_answers_nothing",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.select();
            let before = Instant::now();
            v.send();
            let second = v.send();
            if before.elapsed() >= LATE {
                return;
            }
            assert!(is_nothing(&second), "{second}");
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
        },
    );
}

#[test]
fn each_dropped_call_starts_the_second_anew() {
    isolated("each_dropped_call_starts_the_second_anew", |s| {
        let mut v = s.viewer();
        v.pair(&s, "zellij", "terminal_4");
        v.select();
        let pause = std::time::Duration::from_millis(700);
        let mut before = Instant::now();
        v.send();
        let mut late = 0;
        // The second of these comes 1.4 s after the call that sent.
        for _ in 0..2 {
            std::thread::sleep(pause);
            let start = Instant::now();
            v.send();
            late += usize::from(before.elapsed() >= LATE);
            before = start;
        }
        let sent = v.sent(&s, 1);
        assert!(sent.len() <= 1 + late, "{late} late: {sent:?}");
    });
}

#[test]
fn a_call_while_a_send_is_under_way_is_dropped_also_after_a_second() {
    isolated(
        "a_call_while_a_send_is_under_way_is_dropped_also_after_a_second",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.select();
            s.hold();
            v.send();
            std::thread::sleep(APART);
            let second = v.send();
            s.release();
            assert!(is_nothing(&second), "{second}");
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
        },
    );
}

// Several tools paired and none used yet.

#[test]
fn with_two_tools_paired_it_is_the_multiplexer_s_pane_until_one_is_used() {
    isolated(
        "with_two_tools_paired_it_is_the_multiplexer_s_pane_until_one_is_used",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "7"}));
            v.select();
            assert_handle(&v.send());
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
            // Once one is used, that one.
            std::thread::sleep(APART);
            v.ok("user.send", json!({"target": "wezterm"}));
            v.sent(&s, 2);
            s.clear_calls();
            let result = v.send();
            assert_eq!(result["target"], "wezterm", "{result}");
            assert_eq!(v.sent(&s, 1), [wezterm_paste("7", &text())]);
        },
    );
}

#[test]
fn in_tmux_with_two_tools_paired_it_is_the_tmux_pane() {
    isolated_in(
        Mux::Tmux,
        "in_tmux_with_two_tools_paired_it_is_the_tmux_pane",
        |s| {
            s.tmux_panes(&[("%1", "pathlamp", "/srv/own"), ("%2", "claude", "/srv/sub")]);
            let mut v = s.viewer();
            v.pair(&s, "tmux", "%2");
            v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "7"}));
            v.select();
            let result = v.send();
            assert_eq!(result["target"], "tmux", "{result}");
            assert_tmux_paste(&v.sent(&s, 2), "%2", &text());
        },
    );
}

#[test]
fn outside_a_multiplexer_with_two_tools_paired_it_is_send_no_target() {
    isolated_in(
        Mux::Neither,
        "outside_a_multiplexer_with_two_tools_paired_it_is_send_no_target",
        |s| {
            let mut v = s.viewer_with("vi", "[send.kitty]\nto = \"unix:/nowhere\"\n");
            v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "7"}));
            v.ok("user.send_pane", json!({"tool": "kitty", "pane": "id:4"}));
            v.select();
            let error = v.dispatch("view.send", json!({})).unwrap_err();
            assert_eq!(error["code"], 1004, "{error}");
            assert_eq!(error["data"]["kind"], "send.no_target", "{error}");
            v.settle();
            assert!(!v.list_is_open(), "{}", v.all());
            assert_eq!(s.calls(), []);
        },
    );
}

// A refused call does not start the second. These go on at once; a busy
// machine can only make them pass the more easily.

#[test]
fn a_send_right_after_one_with_nothing_selected_is_not_dropped() {
    isolated(
        "a_send_right_after_one_with_nothing_selected_is_not_dropped",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            let error = v.dispatch("view.send", json!({})).unwrap_err();
            assert_eq!(error["data"]["kind"], "sel.none", "{error}");
            v.select();
            assert_handle(&v.send());
            assert_eq!(v.sent(&s, 1), [paste("terminal_4", &text())]);
        },
    );
}

#[test]
fn a_send_right_after_there_was_no_list_to_be_had_is_not_dropped() {
    isolated_in(
        Mux::Neither,
        "a_send_right_after_there_was_no_list_to_be_had_is_not_dropped",
        |s| {
            let mut v = s.viewer();
            v.select();
            let error = v.dispatch("view.send", json!({})).unwrap_err();
            assert_eq!(error["data"]["kind"], "send.no_pane_list", "{error}");
            v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "7"}));
            let result = v.send();
            assert!(result["job"].is_string(), "{result}");
            assert_eq!(v.sent(&s, 1), [wezterm_paste("7", &text())]);
        },
    );
}

#[test]
fn a_declared_send_runs_with_nothing_selected() {
    isolated("a_declared_send_runs_with_nothing_selected", |s| {
        let mut v = s.viewer_with("vi", "[commands.send]\nrun = \"declared\"\n");
        let result = v.send();
        assert!(result["job"].is_string(), "{result}");
        let sent = v.sent(&s, 1);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].argv, ["declared"]);
        assert!(!v.list_is_open(), "{}", v.all());
    });
}

#[test]
fn a_declared_send_refuses_template_as_user_send_does() {
    isolated("a_declared_send_refuses_template_as_user_send_does", |s| {
        let mut v = s.viewer_with("vi", "[commands.send]\nrun = \"declared\"\n");
        v.select();
        let params = json!({"template": "refactor"});
        let wanted = v.dispatch("user.send", params.clone()).unwrap_err();
        let error = v.dispatch("view.send", params).unwrap_err();
        assert_eq!(error["code"], wanted["code"], "{error} for {wanted}");
        assert_eq!(
            error["data"]["kind"], wanted["data"]["kind"],
            "{error} for {wanted}"
        );
        v.settle();
        assert_eq!(s.calls(), []);
        assert!(!v.list_is_open(), "{}", v.all());
    });
}

// What the review found.

fn assert_nothing_selected(v: &mut Viewer, params: Value) {
    let error = v.dispatch("view.send", params.clone()).unwrap_err();
    assert_eq!(error["data"]["kind"], "sel.none", "{params}: {error}");
}

#[test]
fn with_nothing_selected_it_is_sel_none_whatever_else_is_wrong() {
    isolated_in(
        Mux::Neither,
        "with_nothing_selected_it_is_sel_none_whatever_else_is_wrong",
        |s| {
            let mut v = s.viewer();
            // No list to be had.
            assert_nothing_selected(&mut v, json!({}));
            v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "7"}));
            assert_nothing_selected(&mut v, json!({"template": "nothing"}));
            // Two paired, and none used.
            v.ok("user.send_pane", json!({"tool": "kitty", "pane": "id:4"}));
            assert_nothing_selected(&mut v, json!({}));
        },
    );
}

#[test]
fn a_declared_send_that_runs_on_does_not_drop_a_call_a_second_later() {
    isolated(
        "a_declared_send_that_runs_on_does_not_drop_a_call_a_second_later",
        |s| {
            let stub = s.path("bin").join("declared");
            let script = std::fs::read_to_string(&stub).unwrap();
            std::fs::write(&stub, script.replace("exit 0", "exec sleep 8")).unwrap();
            let mut v = s.viewer_with("vi", "[commands.send]\nrun = \"declared\"\n");
            v.select();
            let first = v.send();
            assert_eq!(v.sent(&s, 1).len(), 1);
            std::thread::sleep(APART);
            let second = v.send();
            for started in [&first, &second] {
                assert!(started["job"].is_string(), "{started}");
                v.ok("job.cancel", json!({"job": started["job"]}));
            }
        },
    );
}
