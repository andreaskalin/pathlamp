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

// `S` held down. A gap of `LATE` or more between two presses may rightly
// let one more send through, and is counted; nothing else is allowed for.

#[test]
fn shift_s_held_down_sends_once() {
    isolated("shift_s_held_down_sends_once", |s| {
        for (profile, way) in [("vi", None), ("less", Some(line_keys("less")))] {
            let mut v = s.viewer_with(profile, "");
            v.pair(&s, "zellij", "terminal_2");
            choose(&mut v, way);
            let late = v.hold_key("S", |_, _| {});
            let sent = v.sent(&s, 1);
            assert!(
                sent.len() <= 1 + late,
                "{profile}, {late} late presses: {} sends",
                sent.len()
            );
            assert_eq!(sent[0], paste("terminal_2", &refactor(LINES, 1)));
        }
    });
}

#[test]
fn shift_s_held_down_sends_once_also_when_the_send_takes_long() {
    isolated(
        "shift_s_held_down_sends_once_also_when_the_send_takes_long",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_2");
            v.select();
            s.hold();
            // Every press comes while the send is under way.
            v.hold_key("S", |_, _| {});
            s.release();
            assert_eq!(v.sent(&s, 1), [paste("terminal_2", &refactor(LINES, 1))]);
        },
    );
}

// Enter held down in the list. Once the list has closed, its repeats
// reach the document.

/// Three links to `a.md` and enough text below to scroll.
fn linked() -> String {
    let filler: String = (1..=40).map(|n| format!("p{n}\n\n")).collect();
    format!("[a](a.md)\n\nalpha\n\n[b](a.md)\n\n{filler}")
}

/// A viewer in `profile` with the first link selected and the word
/// `alpha` too.
fn on_a_link(s: &Scratch, profile: &str) -> Viewer {
    std::fs::write(s.path("a.md"), "# a\n\ntext\n").unwrap();
    let mut v = s.viewer_on("doc.md", &linked(), profile, "");
    v.ok("view.goto", json!({"target": "link", "direction": "next"}));
    v.set_selection(11, 16);
    v
}

/// The name of the current document.
fn current(v: &mut Viewer) -> String {
    let path = v.ok("session.info", json!({}))["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned();
    if path.starts_with("results:") {
        return "results".to_owned();
    }
    path.rsplit('/').next().unwrap().to_owned()
}

/// All that an Enter in the document could change: the document, where
/// the view is, the selection, the mode and what was copied.
fn place(v: &mut Viewer) -> Value {
    let info = v.ok("view.info", json!({}));
    json!({
        "document": current(v),
        "top": info["top"],
        "cursor": info["cursor"],
        "selection": v.dispatch("sel.get", json!({})).ok(),
        "column": column_is_on(&mut v.view),
        "copied": copied(),
        "history": v.ok("nav.history", json!({})),
    })
}

/// Holds Enter down in the open list, which picks the first row, and
/// checks that there was one send and that nothing else happened. With
/// `slow` the send takes some 1.5 s, so that repeats reach the list
/// before it closes. Returns whether the check could be made: not when a
/// repeat was late, which may rightly let an Enter through.
fn hold_enter_in_the_list(s: &Scratch, v: &mut Viewer, slow: bool, before: &Value) -> bool {
    v.listed();
    if slow {
        s.hold();
    }
    let late = v.hold_key("enter", |_, passed| {
        if passed.as_millis() >= 1500 {
            s.release();
        }
    });
    s.release();
    let sent = v.sent(s, 1);
    assert_eq!(sent.len(), 1, "{sent:?}");
    if late > 0 {
        return false;
    }
    assert!(!v.list_is_open(), "{}", v.all());
    assert_eq!(&place(v), before);
    true
}

#[test]
fn enter_held_down_in_the_list_sends_once_and_follows_no_link() {
    isolated(
        "enter_held_down_in_the_list_sends_once_and_follows_no_link",
        |s| {
            for profile in PROFILES {
                for slow in [false, true] {
                    // A new session each time, with nothing paired.
                    s.clear_calls();
                    let mut v = on_a_link(&s, profile);
                    let before = place(&mut v);
                    v.key("S");
                    if !hold_enter_in_the_list(&s, &mut v, slow, &before) {
                        continue;
                    }
                    // A second without one, and Enter is Enter again: it
                    // follows the link, or in less goes a line down.
                    std::thread::sleep(APART);
                    v.key("enter");
                    if profile == "less" {
                        assert_ne!(place(&mut v), before, "{profile}, slow {slow}");
                    } else {
                        assert_eq!(current(&mut v), "a.md", "{profile}, slow {slow}");
                    }
                }
            }
        },
    );
}

#[test]
fn enter_held_down_in_the_list_copies_nothing_in_the_cursor_mode() {
    isolated(
        "enter_held_down_in_the_list_copies_nothing_in_the_cursor_mode",
        |s| {
            std::fs::write(s.path("a.md"), "# a\n").unwrap();
            for profile in PROFILES {
                s.clear_calls();
                let mut v = s.viewer_on("doc.md", &linked(), profile, "");
                // The line of the first link, with the cursor on it.
                v.keys(if profile == "less" { "esc v V" } else { "V" });
                let before = place(&mut v);
                assert_eq!(before["column"], true, "{profile}");
                v.key("S");
                if !hold_enter_in_the_list(&s, &mut v, false, &before) {
                    continue;
                }
                std::thread::sleep(APART);
                v.key("enter");
                assert_eq!(copied().len(), 1, "{profile}: Enter copies again");
            }
        },
    );
}

/// A viewer on a list of results, two characters of its first line
/// selected.
fn on_results(s: &Scratch) -> Viewer {
    let mut v = s.viewer_on("lines.txt", "x one\nno\nx two\nno\nx three\n", "vi", "");
    v.ok(
        "search.filter_lines",
        json!({"pattern": "x", "mode": "regex"}),
    );
    v.ok(
        "sel.set",
        json!({"range": {"start": {"line": 1, "col": 1}, "end": {"line": 1, "col": 3}}}),
    );
    assert_eq!(current(&mut v), "results");
    v
}

#[test]
fn enter_held_down_in_the_list_opens_no_entry_of_a_list_of_results() {
    isolated(
        "enter_held_down_in_the_list_opens_no_entry_of_a_list_of_results",
        |s| {
            let mut v = on_results(&s);
            let before = place(&mut v);
            v.key("S");
            if !hold_enter_in_the_list(&s, &mut v, false, &before) {
                return;
            }
            std::thread::sleep(APART);
            v.key("enter");
            assert_eq!(current(&mut v), "lines.txt");
        },
    );
}

#[test]
fn a_key_other_than_enter_ends_the_dropping_at_once() {
    isolated("a_key_other_than_enter_ends_the_dropping_at_once", |s| {
        for profile in ["vi", "emacs"] {
            s.clear_calls();
            let mut v = on_a_link(&s, profile);
            // The list opened by the command, not by `S`.
            v.ok("prompt.open", json!({"kind": "panes"}));
            v.listed();
            let picked = Instant::now();
            v.key("enter");
            v.wait("sent to terminal_2");
            v.key("enter");
            if picked.elapsed() < LATE {
                assert_eq!(current(&mut v), "doc.md", "{profile}: dropped");
            }
            if current(&mut v) != "doc.md" {
                continue;
            }
            v.key("r");
            v.key("enter");
            assert_eq!(current(&mut v), "a.md", "{profile}");
        }
    });
}

#[test]
fn enter_is_not_dropped_after_a_send_that_had_no_list() {
    isolated("enter_is_not_dropped_after_a_send_that_had_no_list", |s| {
        let mut v = on_a_link(&s, "vi");
        v.pair(&s, "zellij", "terminal_2");
        v.key("S");
        v.wait("sent to terminal_2");
        assert_eq!(v.sent(&s, 1).len(), 1);
        v.key("enter");
        assert_eq!(current(&mut v), "a.md");
    });
}

// What stays as it is. These also show that the set-ups above are ones
// where an Enter does something.

/// Opens the list by the command, picks its first row by the command,
/// and waits for the delivery.
fn send_from_the_list(v: &mut Viewer) {
    v.ok("prompt.open", json!({"kind": "panes"}));
    v.listed();
    v.ok("prompt.accept", json!({}));
    v.wait("sent to terminal_2");
}

#[test]
fn guard_enter_follows_a_link_a_second_after_a_delivery_from_the_list() {
    isolated(
        "guard_enter_follows_a_link_a_second_after_a_delivery_from_the_list",
        |s| {
            for profile in PROFILES {
                let mut v = on_a_link(&s, profile);
                let before = place(&mut v);
                send_from_the_list(&mut v);
                assert_eq!(place(&mut v), before, "{profile}");
                std::thread::sleep(APART);
                v.key("enter");
                if profile == "less" {
                    assert_ne!(place(&mut v), before, "{profile}");
                } else {
                    assert_eq!(current(&mut v), "a.md", "{profile}");
                }
            }
        },
    );
}

#[test]
fn guard_enter_opens_an_entry_a_second_after_a_delivery_from_the_list() {
    isolated(
        "guard_enter_opens_an_entry_a_second_after_a_delivery_from_the_list",
        |s| {
            let mut v = on_results(&s);
            send_from_the_list(&mut v);
            std::thread::sleep(APART);
            v.key("enter");
            assert_eq!(current(&mut v), "lines.txt");
        },
    );
}

#[test]
fn guard_enter_follows_at_once_after_escape_from_the_list() {
    isolated(
        "guard_enter_follows_at_once_after_escape_from_the_list",
        |s| {
            let mut v = on_a_link(&s, "vi");
            v.ok("prompt.open", json!({"kind": "panes"}));
            v.listed();
            v.key("esc");
            v.key("enter");
            assert_eq!(current(&mut v), "a.md");
            assert_eq!(s.sent(), []);
        },
    );
}

#[test]
fn guard_user_send_of_a_script_sends_twice_and_enter_follows_at_once() {
    isolated(
        "guard_user_send_of_a_script_sends_twice_and_enter_follows_at_once",
        |s| {
            let mut v = on_a_link(&s, "vi");
            v.pair(&s, "zellij", "terminal_2");
            v.ok("user.send", json!({}));
            v.ok("user.send", json!({}));
            assert_eq!(v.sent(&s, 2).len(), 2);
            v.key("enter");
            assert_eq!(current(&mut v), "a.md");
        },
    );
}

#[test]
fn guard_enter_follows_at_once_after_a_file_picked_in_the_finder() {
    isolated(
        "guard_enter_follows_at_once_after_a_file_picked_in_the_finder",
        |s| {
            std::fs::write(s.path("a.md"), "# a\n").unwrap();
            std::fs::write(s.path("zzlinks.md"), "[a](a.md)\n").unwrap();
            let mut v = s.viewer();
            v.keys("g f");
            v.insert("zzlinks");
            v.wait("zzlinks.md");
            v.key("enter");
            v.until("the file", |v| current(v) == "zzlinks.md");
            v.ok("view.goto", json!({"target": "link", "direction": "next"}));
            v.key("enter");
            assert_eq!(current(&mut v), "a.md");
        },
    );
}

#[test]
fn guard_enter_copies_in_the_cursor_mode_a_second_after_a_delivery() {
    isolated(
        "guard_enter_copies_in_the_cursor_mode_a_second_after_a_delivery",
        |s| {
            std::fs::write(s.path("a.md"), "# a\n").unwrap();
            for profile in PROFILES {
                let mut v = s.viewer_on("doc.md", &linked(), profile, "");
                v.keys(if profile == "less" { "esc v V" } else { "V" });
                let before = place(&mut v);
                assert_eq!(before["column"], true, "{profile}");
                send_from_the_list(&mut v);
                assert_eq!(place(&mut v), before, "{profile}");
                std::thread::sleep(APART);
                v.key("enter");
                assert_eq!(copied().len(), 1, "{profile}");
            }
        },
    );
}

// An `S` held down that opened the list is not typed into it.

/// The prompt's line of the list of panes, with `typed` in it.
fn line_of(typed: &str) -> String {
    format!("send to: {typed}").trim_end().to_owned()
}

fn prompt_line(v: &mut Viewer) -> String {
    v.last().trim().to_owned()
}

#[test]
fn shift_s_held_down_opens_the_list_and_types_nothing_into_it() {
    isolated(
        "shift_s_held_down_opens_the_list_and_types_nothing_into_it",
        |s| {
            for slow in [false, true] {
                let mut v = s.viewer();
                v.select();
                if slow {
                    s.hold();
                }
                let late = v.hold_key("S", |_, passed| {
                    if passed.as_millis() >= 1500 {
                        s.release();
                    }
                });
                s.release();
                v.listed();
                v.settle();
                assert_eq!(s.sent(), [], "slow {slow}");
                // After a late press the rest are rightly typed.
                if late == 0 {
                    assert_eq!(prompt_line(&mut v), line_of(""), "slow {slow}");
                    assert_eq!(v.rows(), 3, "slow {slow}: {}", v.all());
                }
            }
        },
    );
}

#[test]
fn shift_s_held_down_while_the_pane_is_refused_types_nothing_into_the_list() {
    isolated(
        "shift_s_held_down_while_the_pane_is_refused_types_nothing_into_the_list",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.select();
            let mut left = panes();
            left.retain(|p| p["id"] != 4);
            s.panes(&left);
            let late = v.hold_key("S", |_, _| {});
            v.listed();
            v.settle();
            assert_eq!(s.sent(), []);
            if late == 0 {
                assert_eq!(prompt_line(&mut v), line_of(""));
                assert_eq!(v.rows(), 2, "{}", v.all());
            }
        },
    );
}

#[test]
fn after_another_key_shift_s_is_typed_in_the_list_at_once() {
    isolated(
        "after_another_key_shift_s_is_typed_in_the_list_at_once",
        |s| {
            let mut v = s.viewer();
            v.select();
            v.key("S");
            v.listed();
            v.key("u");
            v.key("S");
            assert_eq!(prompt_line(&mut v), line_of("uS"));
        },
    );
}

#[test]
fn a_second_without_shift_s_and_it_is_typed_in_the_list() {
    isolated(
        "a_second_without_shift_s_and_it_is_typed_in_the_list",
        |s| {
            let mut v = s.viewer();
            v.select();
            v.key("S");
            v.listed();
            std::thread::sleep(APART);
            v.key("S");
            assert_eq!(prompt_line(&mut v), line_of("S"));
        },
    );
}

#[test]
fn guard_shift_s_is_typed_at_once_in_a_list_opened_by_the_command() {
    isolated(
        "guard_shift_s_is_typed_at_once_in_a_list_opened_by_the_command",
        |s| {
            let mut v = s.viewer();
            v.select();
            v.ok("prompt.open", json!({"kind": "panes"}));
            v.listed();
            v.key("S");
            assert_eq!(prompt_line(&mut v), line_of("S"));
        },
    );
}

// A dropped call leaves the message.

#[test]
fn where_the_text_went_stays_on_the_screen_while_shift_s_is_held() {
    isolated(
        "where_the_text_went_stays_on_the_screen_while_shift_s_is_held",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_2");
            v.select();
            let late = v.hold_key("S", |_, _| {});
            v.settle();
            // A late press sends again, which tells it again.
            if late == 0 {
                let line = v.last();
                assert!(line.contains("sent to terminal_2"), "{line:?}");
            }
        },
    );
}

#[test]
fn shift_s_pressed_again_at_once_leaves_the_message() {
    isolated("shift_s_pressed_again_at_once_leaves_the_message", |s| {
        let mut v = s.viewer();
        v.pair(&s, "zellij", "terminal_2");
        v.select();
        let before = Instant::now();
        v.key("S");
        v.wait("sent to terminal_2");
        v.key("S");
        if before.elapsed() < LATE {
            let line = v.last();
            assert!(line.contains("sent to terminal_2"), "{line:?}");
        }
    });
}

// The list after a refused send has no row selected; the one opened
// because nothing is paired has the first.

#[test]
fn with_nothing_paired_the_first_row_is_selected() {
    isolated("with_nothing_paired_the_first_row_is_selected", |s| {
        let mut v = s.viewer();
        v.select();
        v.key("S");
        v.listed();
        let row = v.selected().expect("a row is selected");
        assert!(row.contains("terminal_2"), "{row:?}");
    });
}

#[test]
fn after_a_refused_send_no_row_is_selected_and_enter_picks_nothing() {
    isolated(
        "after_a_refused_send_no_row_is_selected_and_enter_picks_nothing",
        |s| {
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_4");
            v.select();
            let mut left = panes();
            left.retain(|p| p["id"] != 4);
            s.panes(&left);
            v.key("S");
            v.listed();
            assert_eq!(v.selected(), None, "{}", v.all());
            v.key("enter");
            v.hold_key("enter", |_, _| {});
            v.settle();
            assert!(v.list_is_open(), "{}", v.all());
            assert_eq!(s.sent(), []);
            assert_eq!(v.paired("zellij"), "terminal_4");
            // Moving selects, and Enter then picks.
            v.key("down");
            v.key("enter");
            v.wait("sent to terminal_2");
            assert_eq!(v.sent(&s, 1), [paste("terminal_2", &refactor(LINES, 1))]);
        },
    );
}

#[test]
fn shift_s_right_after_nothing_was_selected_sends() {
    isolated("shift_s_right_after_nothing_was_selected_sends", |s| {
        let mut v = s.viewer();
        v.pair(&s, "zellij", "terminal_2");
        v.key("S");
        v.keys("V j");
        v.key("S");
        assert_eq!(v.sent(&s, 1), [paste("terminal_2", &refactor(LINES, 1))]);
    });
}

// The second of Enter counts from the closing of the list or the last
// Enter, whichever is later.

/// Picks the first row by one Enter in a send that takes 1.5 s, and
/// waits for the list to close. Returns a moment before it closed.
fn pick_slowly(s: &Scratch, v: &mut Viewer) -> Instant {
    v.ok("prompt.open", json!({"kind": "panes"}));
    v.listed();
    s.hold();
    v.key("enter");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    s.release();
    let mut open = Instant::now();
    v.until("the list to close", |v| {
        let asked = Instant::now();
        let is_open = v.list_is_open();
        if is_open {
            open = asked;
        }
        !is_open
    });
    open
}

#[test]
fn enter_right_after_a_slow_send_has_closed_the_list_is_dropped() {
    isolated(
        "enter_right_after_a_slow_send_has_closed_the_list_is_dropped",
        |s| {
            let mut v = on_a_link(&s, "vi");
            let open = pick_slowly(&s, &mut v);
            v.key("enter");
            if open.elapsed() < LATE {
                assert_eq!(current(&mut v), "doc.md");
            }
        },
    );
}

#[test]
fn guard_enter_follows_more_than_a_second_after_a_slow_send_has_closed() {
    isolated(
        "guard_enter_follows_more_than_a_second_after_a_slow_send_has_closed",
        |s| {
            let mut v = on_a_link(&s, "vi");
            pick_slowly(&s, &mut v);
            std::thread::sleep(APART);
            v.key("enter");
            assert_eq!(current(&mut v), "a.md");
        },
    );
}

#[test]
fn a_send_of_a_script_does_not_drop_shift_s() {
    isolated("a_send_of_a_script_does_not_drop_shift_s", |s| {
        for under_way in [false, true] {
            s.clear_calls();
            let mut v = s.viewer();
            v.pair(&s, "zellij", "terminal_2");
            v.select();
            if under_way {
                s.hold();
            }
            v.ok("user.send", json!({}));
            v.key("S");
            s.release();
            let one = paste("terminal_2", &refactor(LINES, 1));
            assert_eq!(v.sent(&s, 2), [one.clone(), one], "under way {under_way}");
        }
    });
}
