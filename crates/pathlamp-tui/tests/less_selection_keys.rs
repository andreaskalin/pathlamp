//! A selection made with the mouse, by the keys of the less profile: `y`
//! copies it, `esc` ends it, and the `esc` sequences are reached with it
//! and without.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// A viewer in `profile` on 30 lines, ten lines down, with `word-19`
/// dragged over.
fn dragged(profile: &str) -> (EventLoop, TempDir) {
    let text: String = (1..=30).map(|n| format!("word-{n} tail\n")).collect();
    let (mut view, tmp) = selecting_wide(&text, "doc.txt");
    ok(&mut view, "keys.profile", json!({"name": profile}));
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 10}),
    );
    drag_word(&mut view);
    (view, tmp)
}

fn drag_word(view: &mut EventLoop) {
    let from = cell_of(view, "word-19", 0);
    let to = cell_of(view, "word-19", 6);
    drag(view, from, to);
    assert_eq!(selected(view).as_deref(), Some("word-19"));
}

/// The commands `keys` ran.
fn ran(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let fed = ok(view, "keys.feed", json!({"keys": keys}));
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            assert_eq!(d["error"], Value::Null, "{fed}");
            d["command"].as_str().unwrap().to_owned()
        })
        .collect()
}

#[test]
fn y_copies_the_dragged_selection_where_the_text_stands() {
    let (mut view, _tmp) = dragged("less");
    let before = top(&mut view);

    key(&mut view, "y");

    assert_eq!(copied(), ["word-19"]);
    assert_eq!(top(&mut view), before);
    assert_eq!(selected(&mut view), None);
}

#[test]
fn without_a_selection_y_goes_a_line_up() {
    let (mut view, _tmp) = dragged("less");
    key(&mut view, "y");
    let before = top(&mut view);

    key(&mut view, "y");

    assert_eq!(top(&mut view), before - 1);
    assert_eq!(copied(), ["word-19"]);
}

#[test]
fn the_selection_ends_after_y_in_emacs_and_vi_as_well() {
    for profile in ["vi", "emacs"] {
        let (mut view, _tmp) = dragged(profile);
        let before = top(&mut view);
        key(&mut view, "y");
        assert_eq!(copied(), ["word-19"], "{profile}");
        assert_eq!(top(&mut view), before, "{profile}");
        assert_eq!(selected(&mut view), None, "{profile}");
    }
}

#[test]
fn esc_ends_the_selection_at_once() {
    let (mut view, _tmp) = dragged("less");
    let before = top(&mut view);

    assert_eq!(ran(&mut view, "esc"), ["sel.clear"]);

    assert_eq!(selected(&mut view), None);
    assert_eq!(top(&mut view), before);
    assert!(copied().is_empty());
}

/// The key after `esc` comes by itself, as typed by hand.
#[test]
fn an_esc_sequence_typed_key_by_key_with_a_selection_runs() {
    let cases = [
        ("u", "search.clear"),
        ("v", "view.column enabled=true"),
        ("t", "prompt.open kind=headings"),
    ];
    for (second, command) in cases {
        let (mut view, _tmp) = dragged("less");
        key(&mut view, "esc");
        assert_eq!(ran(&mut view, second), [command], "esc {second}");
        assert_eq!(selected(&mut view), None, "esc {second}");
    }
}

#[test]
fn the_same_sequences_run_without_a_selection() {
    let (mut view, _tmp) = dragged("less");
    key(&mut view, "y");
    key(&mut view, "esc");
    assert_eq!(ran(&mut view, "u"), ["search.clear"]);
}

#[test]
fn another_key_after_esc_does_what_it_does_by_itself() {
    let (mut view, _tmp) = dragged("less");
    let before = top(&mut view);
    key(&mut view, "esc");

    assert_eq!(ran(&mut view, "j"), ["view.scroll unit=line"]);

    assert_eq!(top(&mut view), before + 1);
}

#[test]
fn a_second_selection_is_ended_by_one_esc() {
    let (mut view, _tmp) = dragged("less");
    key(&mut view, "esc");
    drag_word(&mut view);

    assert_eq!(ran(&mut view, "esc"), ["sel.clear"]);

    assert_eq!(selected(&mut view), None);
}

/// In the help, which is no file, so that no editor is started.
#[test]
fn v_is_open_in_editor_as_capital_e_is() {
    let (mut view, _tmp) = selecting_wide("one\ntwo\n", "doc.txt");
    ok(&mut view, "keys.profile", json!({"name": "less"}));
    ok(&mut view, "help.open", json!({}));
    let by_e = ok(&mut view, "keys.feed", json!({"keys": "E"}))["dispatched"].clone();
    let by_v = ok(&mut view, "keys.feed", json!({"keys": "v"}))["dispatched"].clone();
    assert_eq!(by_v[0]["command"], "user.open_editor", "{by_v}");
    assert_eq!(by_v, by_e);
}
