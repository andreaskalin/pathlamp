//! `view.send` on a key of the reader's own, held down (release 5,
//! send-key): what is dropped is the key that ran the command, not `S`.
//! The fakes and the isolation are in `view_send_common`.

#![cfg(unix)]

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_selection_common;
mod view_send_common;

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
