//! `n` goes on in the direction of the search and `N` against it, by
//! key (P108): after `?`, after a backward search by command and after
//! a backward prompt opened by command.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::{here, place};
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

const PROFILES: [&str; 3] = ["vi", "less", "emacs"];

/// Forty lines, `needle` on lines 5, 15, 25 and 35.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            5 | 15 | 25 | 35 => format!("row {n} needle\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

/// A viewer with the key profile `profile` and the cursor on `line`.
fn at(profile: &str, line: usize) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting_wide(&text(), "a.txt");
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    ok(&mut view, "view.cursor", json!({ "line": line }));
    (view, dir)
}

fn line(view: &mut EventLoop) -> u64 {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

fn backward_by_key(view: &mut EventLoop) {
    key(view, "?");
    insert(view, "needle");
    key(view, "enter");
}

/// The line after each of `keys`.
fn lines_after(view: &mut EventLoop, keys: &[&str]) -> Vec<u64> {
    keys.iter()
        .map(|notation| {
            key(view, notation);
            line(view)
        })
        .collect()
}

#[test]
fn after_question_mark_n_goes_back_and_capital_n_forward_in_every_profile() {
    for profile in PROFILES {
        let (mut view, _dir) = at(profile, 22);
        backward_by_key(&mut view);
        assert_eq!(line(&mut view), 15, "{profile}");

        let lines = lines_after(&mut view, &["n", "n", "N", "N", "n"]);

        assert_eq!(lines, [5, 35, 5, 15, 5], "{profile}");
    }
}

#[test]
fn after_question_mark_a_typed_count_counts_in_the_new_direction() {
    for profile in PROFILES {
        let (mut view, _dir) = at(profile, 38);
        backward_by_key(&mut view);
        assert_eq!(line(&mut view), 35, "{profile}");

        key(&mut view, "3");
        key(&mut view, "n");
        assert_eq!(line(&mut view), 5, "{profile}");
        key(&mut view, "2");
        key(&mut view, "N");
        assert_eq!(line(&mut view), 25, "{profile}");
    }
}

#[test]
fn after_a_backward_search_by_command_n_goes_back() {
    let (mut view, _dir) = at("vi", 22);
    ok(
        &mut view,
        "search.start",
        json!({ "pattern": "needle", "direction": "backward" }),
    );
    ok(&mut view, "search.accept", json!({}));

    assert_eq!(lines_after(&mut view, &["n", "N"]), [5, 15]);
}

#[test]
fn after_a_backward_prompt_accepted_by_command_n_goes_back() {
    let (mut view, _dir) = at("vi", 22);
    ok(
        &mut view,
        "prompt.open",
        json!({ "kind": "search", "direction": "backward" }),
    );
    insert(&mut view, "needle");
    ok(&mut view, "prompt.accept", json!({}));

    assert_eq!(lines_after(&mut view, &["n", "N"]), [5, 15]);
}

#[test]
fn after_question_mark_n_moves_the_column_cursor_back_from_match_to_match() {
    let (mut view, _dir) = at("vi", 1);
    place(&mut view, 22, 1);
    backward_by_key(&mut view);
    assert_eq!(here(&mut view), (15, 8));

    key(&mut view, "n");
    assert_eq!(here(&mut view), (5, 7));
    key(&mut view, "N");
    assert_eq!(here(&mut view), (15, 8));
}
