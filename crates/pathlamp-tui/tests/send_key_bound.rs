//! `view.send` on a key of the reader's own, held down (release 5,
//! send-key): what is dropped is the key that ran the command, not `S`,
//! whatever a script does meanwhile.
//! The fakes and the isolation are in `view_send_common`.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;
mod view_send_common;

use std::time::Instant;

use serde_json::json;
use view_send_common::*;

fn bind(v: &mut Viewer, context: &str, keys: &str, command: &str) {
    v.ok(
        "keys.bind",
        json!({"context": context, "keys": keys, "command": command}),
    );
}

#[test]
fn a_sequence_whose_last_key_is_held_down_types_nothing_into_the_list() {
    isolated(
        "a_sequence_whose_last_key_is_held_down_types_nothing_into_the_list",
        |s| {
            let mut v = s.viewer();
            bind(&mut v, "document", "g s", "view.send template=fix");
            v.select();
            v.key("g");
            let late = v.hold_key("s", |_, _| {});
            v.listed();
            if late == 0 {
                assert_eq!(v.last().trim(), "send to:");
                // `S` ran nothing here, and is a letter.
                v.key("S");
                assert_eq!(v.last().trim(), "send to: S");
            }
            assert_eq!(s.sent(), []);
        },
    );
}

#[test]
fn another_key_that_picks_is_dropped_after_the_list_has_closed() {
    isolated(
        "another_key_that_picks_is_dropped_after_the_list_has_closed",
        |s| {
            let mut v = s.viewer();
            bind(&mut v, "prompt", "ctrl-j", "prompt.accept");
            bind(&mut v, "document", "ctrl-j", "sel.clear");
            v.select();
            v.key("S");
            v.listed();
            let late = v.hold_key("ctrl-j", |_, _| {});
            assert_eq!(v.sent(&s, 1).len(), 1);
            if late == 0 {
                v.ok("sel.get", json!({}));
            }
        },
    );
}

#[test]
fn a_list_that_cannot_be_read_is_not_opened_again_by_the_key_held_down() {
    isolated(
        "a_list_that_cannot_be_read_is_not_opened_again_by_the_key_held_down",
        |s| {
            let mut v = s.viewer();
            v.select();
            std::fs::write(s.path("panes.json"), "no list").unwrap();
            let late = v.hold_key("S", |_, _| {});
            v.settle();
            if late == 0 {
                assert_eq!(s.calls().len(), 1, "{:?}", s.calls());
                assert!(!v.list_is_open(), "{}", v.all());
                assert!(v.last().contains("pane list"), "{:?}", v.last());
            }
        },
    );
}

/// Presses `S`, which begins a longer sequence too, and lets the time for
/// the next key run out.
fn press_and_wait(v: &mut Viewer) {
    v.key("S");
    assert!(v.view.key_deadline().is_some(), "the sequence is pending");
    v.view.turn().unwrap();
}

#[test]
fn a_key_that_also_begins_a_sequence_types_nothing_into_the_list() {
    isolated(
        "a_key_that_also_begins_a_sequence_types_nothing_into_the_list",
        |s| {
            for refused in [false, true] {
                let mut v = s.viewer();
                bind(&mut v, "document", "S x", "sel.clear");
                // Without a key of its own `S` would only wait for the x.
                bind(&mut v, "document", "S", "view.send");
                if refused {
                    v.pair(&s, "zellij", "terminal_4");
                    let mut left = panes();
                    left.retain(|p| p["id"] != 4);
                    s.panes(&left);
                }
                v.select();
                let pressed = Instant::now();
                press_and_wait(&mut v);
                let late = v.hold_key_down_since(pressed, "S", |_, _| {});
                v.listed();
                if late == 0 {
                    assert_eq!(v.last().trim(), "send to:", "refused {refused}");
                }
            }
        },
    );
}

/// What a script may do while a key is held down.
const SCRIPTS: [(&str, &str); 3] = [
    ("view.send", "{}"),
    ("keys.feed", r#"{"keys": "S"}"#),
    ("prompt.accept", "{}"),
];

#[test]
fn a_script_does_not_end_the_dropping_of_the_key_held_down_in_the_list() {
    isolated(
        "a_script_does_not_end_the_dropping_of_the_key_held_down_in_the_list",
        |s| {
            // Every pick is refused, so that the list stays.
            for method in ["view.send", "prompt.accept"] {
                s.panes(&panes());
                let mut v = s.viewer();
                v.select();
                let pressed = Instant::now();
                v.key("S");
                v.listed();
                s.panes(&panes()[..1]);
                let _ = v.dispatch(method, json!({}));
                let late = v.hold_key_down_since(pressed, "S", |_, _| {});
                if late == 0 {
                    assert_eq!(v.last().trim(), "send to:", "{method}");
                }
            }
        },
    );
}

#[test]
fn a_script_does_not_end_the_dropping_of_enter_after_the_list_has_closed() {
    isolated(
        "a_script_does_not_end_the_dropping_of_enter_after_the_list_has_closed",
        |s| {
            for (method, params) in SCRIPTS {
                s.clear_calls();
                let mut v = s.viewer();
                bind(&mut v, "document", "enter", "sel.clear");
                v.select();
                v.key("S");
                v.listed();
                v.key("enter");
                v.wait("sent to terminal_2");
                let before = Instant::now();
                v.key("enter");
                let _ = v.dispatch(method, serde_json::from_str(params).unwrap());
                v.key("enter");
                if before.elapsed() < LATE {
                    let selected = v.dispatch("sel.get", json!({}));
                    assert!(selected.is_ok(), "{method}: {selected:?}");
                }
            }
        },
    );
}
