//! The end of the cursor mode is known to the session before the next
//! command (release 2, cursor-mode-end-told): the session's cursor stays on
//! the character it was on, as after `view.column enabled=false`, however the
//! mode ends, in one request and in several, and also after the loop has
//! turned (panes-keep-match).
//!
//! Nothing turns the loop between the commands asked in the first three.
//! `cursor_mode_end_told_guards.rs` has the ways that are right already.

mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;

use mouse_select_common::*;
use prompt_keeps_column_common::{place, position, run};
use serde_json::{Value, json};

mod cursor_mode_end_told_common;
use cursor_mode_end_told_common::*;

/// Where the cursor was put: column 5 of line 3.
fn its_character() -> Value {
    json!({ "line": 3, "col": 5, "offset": 12 })
}

/// The ways the mode ends and the session is not told: a pane takes the
/// focus, or a prompt opens.
fn ways() -> Vec<Way> {
    let open = |kind: &str| ("prompt.open", json!({ "kind": kind }));
    vec![
        (vec![], ("pane.open", json!({ "name": "toc" }))),
        (
            vec![
                ("pane.open", json!({ "name": "toc" })),
                ("pane.focus", json!({ "name": "document" })),
            ],
            ("pane.focus", json!({ "name": "toc" })),
        ),
        (vec![], open("command")),
        (vec![], open("files")),
        (vec![], open("headings")),
        (vec![], open("project")),
    ]
}

/// What `observe` answers after the cursor is put at column 5 and the mode
/// ends: in one request, and in one request each.
fn assert_every_way(observe: &[Command], answer: impl Fn(&[Value]) -> Value, wanted: &Value) {
    let mut different = Vec::new();
    for (before, way) in ways() {
        // A pane's jobs can turn the loop between two requests, which tells
        // the session by chance: with them, one request only.
        let split: &[bool] = if before.is_empty() && way.0 == "prompt.open" {
            &[true, false]
        } else {
            &[true]
        };
        for &together in split {
            let (mut view, _dir) = in_the_mode(&before);
            let mut commands = vec![("view.cursor", json!({ "line": 3, "col": 5 })), way.clone()];
            commands.extend(observe.iter().cloned());
            let answers = run(&mut view, &commands, together);
            let got = answer(&answers);
            if got != *wanted {
                different.push(format!(
                    "{} {}, one request {together}: {got}",
                    way.0, way.1
                ));
            }
        }
    }
    assert!(
        different.is_empty(),
        "for {wanted}:\n{}",
        different.join("\n")
    );
}

#[test]
fn the_session_is_on_the_character_at_the_next_command() {
    assert_every_way(
        &[("session.info", json!({}))],
        |answers| position(answers.last().unwrap()),
        &its_character(),
    );
}

#[test]
fn a_mark_set_next_is_on_the_character() {
    assert_every_way(
        &[
            ("mark.set", json!({ "name": "a" })),
            ("mark.list", json!({})),
        ],
        |answers| answers.last().unwrap()["marks"][0]["location"]["pos"].clone(),
        &its_character(),
    );
}

#[test]
fn back_to_the_place_left_next_is_on_the_character() {
    let mut different = Vec::new();
    for (before, way) in ways() {
        let (mut view, dir) = in_the_mode(&before);
        let other = dir.path().join("other.md");
        let answers = run(
            &mut view,
            &[
                ("view.cursor", json!({ "line": 3, "col": 5 })),
                way.clone(),
                ("nav.goto", json!({ "path": other })),
                ("nav.back", json!({})),
                ("session.info", json!({})),
            ],
            true,
        );
        let got = position(answers.last().unwrap());
        if got != its_character() {
            different.push(format!("{} {}: {got}", way.0, way.1));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

/// The keys of `keys.feed` are commands of one request too.
#[test]
fn the_end_of_the_mode_by_a_key_is_told_in_the_same_turn() {
    let (mut view, _dir) = in_the_mode(&[]);
    ok(&mut view, "view.cursor", json!({ "line": 3, "col": 5 }));
    key(&mut view, ":");
    assert_eq!(place(&mut view), its_character());
}

/// Each command turns the loop once.
#[test]
fn the_session_stays_on_the_character_after_the_loop_has_turned() {
    for (before, way) in ways() {
        let (mut view, _dir) = in_the_mode(&before);
        ok(&mut view, "view.cursor", json!({ "line": 3, "col": 5 }));
        ok(&mut view, way.0, way.1.clone());
        for _ in 0..3 {
            ok(&mut view, "view.info", json!({}));
        }
        assert_eq!(place(&mut view), its_character(), "{} {}", way.0, way.1);
    }
}
