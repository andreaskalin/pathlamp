//! The send key, `S`, on the virtual client (release 5, send-key): what
//! it does in each profile, and a key held down. The command behind it,
//! `view.send`, is tested in `view_send.rs`; the fakes and the isolation
//! are in `view_send_common`.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;
mod view_send_common;

use std::time::Instant;

use prompt_keeps_selection_common::{
    CHARS, LINES, PROFILES, char_keys, column_is_on, line_keys, then,
};
use serde_json::{Value, json};
use view_send_common::*;

/// The ways of selecting the tests go through: the keys, none for a
/// selection made by `sel.set` in the document, and what is selected.
fn ways(profile: &str) -> [(Option<&'static str>, &'static str); 3] {
    [
        (None, LINES),
        (Some(line_keys(profile)), LINES),
        (Some(char_keys(profile)), CHARS),
    ]
}

fn choose(v: &mut Viewer, way: Option<&str>) {
    match way {
        Some(keys) => v.keys(keys),
        None => v.select(),
    }
}

#[test]
fn shift_s_sends_the_selection_and_leaves_it_and_the_mode() {
    isolated(
        "shift_s_sends_the_selection_and_leaves_it_and_the_mode",
        |s| {
            for profile in PROFILES {
                for (way, selected) in ways(profile) {
                    let mut control = s.viewer_with(profile, "");
                    control.pair(&s, "zellij", "terminal_2");
                    choose(&mut control, way);
                    let wanted = then(&mut control.view);

                    let mut v = s.viewer_with(profile, "");
                    v.pair(&s, "zellij", "terminal_2");
                    choose(&mut v, way);
                    v.key("S");
                    v.wait("sent to terminal_2 (claude --resume)");
                    assert_eq!(
                        v.sent(&s, 1),
                        [paste("terminal_2", &refactor(selected, 1))],
                        "{profile} {way:?}"
                    );
                    assert!(!v.list_is_open(), "{profile} {way:?}: {}", v.all());
                    assert_eq!(then(&mut v.view), wanted, "{profile} {way:?}");
                }
            }
        },
    );
}

#[test]
fn with_nothing_paired_shift_s_opens_the_list_and_the_pick_sends() {
    isolated(
        "with_nothing_paired_shift_s_opens_the_list_and_the_pick_sends",
        |s| {
            for profile in PROFILES {
                for (way, selected) in ways(profile) {
                    let mut control = s.viewer_with(profile, "");
                    choose(&mut control, way);
                    let wanted = then(&mut control.view);

                    s.clear_calls();
                    let mut v = s.viewer_with(profile, "");
                    choose(&mut v, way);
                    v.key("S");
                    v.listed();
                    assert_eq!(s.sent(), [], "{profile} {way:?}");
                    v.key("enter");
                    v.wait("sent to terminal_2");
                    assert_eq!(
                        v.sent(&s, 1),
                        [paste("terminal_2", &refactor(selected, 1))],
                        "{profile} {way:?}"
                    );
                    assert_eq!(then(&mut v.view), wanted, "{profile} {way:?}");
                }
            }
        },
    );
}

#[test]
fn a_second_send_needs_the_key_only_and_says_where_the_text_went() {
    isolated(
        "a_second_send_needs_the_key_only_and_says_where_the_text_went",
        |s| {
            let mut v = s.viewer();
            v.select();
            v.key("S");
            v.listed();
            v.key("enter");
            v.wait("sent to terminal_2");
            std::thread::sleep(APART);
            v.key("S");
            v.wait("sent to terminal_2 (claude --resume)");
            assert!(!v.list_is_open(), "{}", v.all());
            let one = paste("terminal_2", &refactor(LINES, 1));
            assert_eq!(v.sent(&s, 2), [one.clone(), one]);
        },
    );
}

#[test]
fn in_tmux_shift_s_lists_then_sends_at_once() {
    isolated_in(Mux::Tmux, "in_tmux_shift_s_lists_then_sends_at_once", |s| {
        s.tmux_panes(&[("%1", "pathlamp", "/srv/own"), ("%2", "claude", "/srv/sub")]);
        let mut v = s.viewer();
        v.select();
        v.key("S");
        v.listed();
        v.key("enter");
        v.wait("sent to %2 (claude)");
        assert_eq!(v.sent(&s, 2)[0].input, refactor(LINES, 1));
        std::thread::sleep(APART);
        s.clear_calls();
        v.key("S");
        let sent = v.sent(&s, 2);
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert_eq!(sent[0].input, refactor(LINES, 1));
        assert_eq!(sent[1].argv[1], "paste-buffer", "{sent:?}");
        assert!(!v.list_is_open(), "{}", v.all());
    });
}

// Nothing selected.

/// Whether `line` names the keys `profile` selects with.
fn says_how_to_select(profile: &str, line: &str) -> bool {
    if profile == "less" {
        line.to_lowercase().contains("esc v")
    } else {
        line.split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "V")
    }
}

#[test]
fn with_nothing_selected_it_says_how_to_select_and_nothing_opens() {
    isolated(
        "with_nothing_selected_it_says_how_to_select_and_nothing_opens",
        |s| {
            for profile in PROFILES {
                for paired in [false, true] {
                    // In the document, and in the cursor mode with no
                    // selection.
                    let mode = if profile == "less" { "esc v" } else { "v" };
                    for before in [None, Some(mode)] {
                        let mut v = s.viewer_with(profile, "");
                        if paired {
                            v.pair(&s, "zellij", "terminal_2");
                        }
                        if let Some(keys) = before {
                            v.keys(keys);
                        }
                        v.key("S");
                        v.settle();
                        let case = format!("{profile}, paired {paired}, {before:?}");
                        let line = v.last();
                        assert!(line.contains("nothing is selected"), "{case}: {line:?}");
                        assert!(says_how_to_select(profile, &line), "{case}: {line:?}");
                        assert!(!v.list_is_open(), "{case}: {}", v.all());
                        assert_eq!(s.calls(), [], "{case}");
                    }
                }
            }
        },
    );
}

#[test]
fn outside_a_multiplexer_with_nothing_paired_shift_s_says_how_to_pair() {
    isolated_in(
        Mux::Neither,
        "outside_a_multiplexer_with_nothing_paired_shift_s_says_how_to_pair",
        |s| {
            let mut v = s.viewer();
            v.select();
            v.key("S");
            v.wait("user.send_pane");
            v.settle();
            assert!(!v.list_is_open(), "{}", v.all());
            assert_eq!(s.calls(), []);
        },
    );
}

