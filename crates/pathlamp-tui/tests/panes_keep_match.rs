//! The focus goes to a pane and comes back, and the session is still on
//! the match of the search, not at the start of its line, so `n` and `N`
//! go on from it (panes-keep-match, release 2).
//!
//! With the cursor mode off this fails for the directory pane only; with
//! it on, for every pane, since the mode ends there. The mode stays
//! ended: only the session's place is asked about.
//! `panes_keep_match_guards.rs` has what is right already.

mod mouse_common;
mod mouse_select_common;
mod panes_match_common;
mod resize_match_common;

use mouse_select_common::*;
use panes_match_common::*;
use pathlamp_tui::{Event, Size};
use resize_match_common::*;
use serde_json::json;

const OPEN_DIR: Step = Command("pane.open", r#"{"name":"dir"}"#);
const TO_DOCUMENT: Step = Command("pane.focus", r#"{"name":"document"}"#);

/// The directory pane, by the keys that give and take the focus in every
/// profile's pane contexts.
const DIR_BY_KEY: [Way; 4] = [
    ("- esc", &[Key("-")], &[Key("esc")]),
    ("- -", &[Key("-")], &[Key("-")]),
    ("- h esc", &[Key("-"), Key("h")], &[Key("esc")]),
    (
        "- filter esc",
        &[Key("-"), Key("f"), Key("a"), Key("esc")],
        &[Key("esc")],
    ),
];

const DIR_BY_COMMAND: [Way; 7] = [
    ("open, focus document", &[OPEN_DIR], &[TO_DOCUMENT]),
    ("open, close", &[OPEN_DIR], &[Command("pane.close", r"{}")]),
    (
        "open, close by name",
        &[OPEN_DIR],
        &[Command("pane.close", r#"{"name":"dir"}"#)],
    ),
    (
        "toggle, toggle",
        &[Command("pane.toggle", r#"{"name":"dir"}"#)],
        &[Command("pane.toggle", r#"{"name":"dir"}"#)],
    ),
    (
        "focus next, next",
        &[
            Command("pane.open", r#"{"name":"dir","focus":false}"#),
            Command("pane.focus", r#"{"direction":"next"}"#),
        ],
        &[Command("pane.focus", r#"{"direction":"next"}"#)],
    ),
    (
        "open, focus prev",
        &[OPEN_DIR],
        &[Command("pane.focus", r#"{"direction":"prev"}"#)],
    ),
    (
        "dir.up with the pane open, focus document",
        &[
            Command("pane.open", r#"{"name":"dir","focus":false}"#),
            Command("dir.up", r"{}"),
        ],
        &[TO_DOCUMENT],
    ),
];

#[test]
fn the_directory_pane_by_keys_keeps_the_match() {
    assert_the_match_is_kept(false, &DIR_BY_KEY);
}

/// `w` is a motion of the cursor mode, so it is a way with the mode off.
#[test]
fn w_from_the_directory_pane_keeps_the_match() {
    assert_the_match_is_kept(false, &[("- w", &[Key("-")], &[Key("w")])]);
}

#[test]
fn the_directory_pane_by_commands_keeps_the_match() {
    assert_the_match_is_kept(false, &DIR_BY_COMMAND);
}

#[test]
fn the_directory_pane_by_the_mouse_keeps_the_match() {
    assert_the_match_is_kept(
        false,
        &[
            ("click on the match's line", &[OPEN_DIR], &[Click("alpha")]),
            (
                "click on an entry, esc",
                &[OPEN_DIR, Key("esc"), ClickEntry],
                &[Key("esc")],
            ),
        ],
    );
}

#[test]
fn a_reload_while_the_directory_pane_has_the_focus_keeps_the_match() {
    assert_a_reload_keeps_the_match(false, &["dir"]);
}

#[test]
fn a_resize_while_the_directory_pane_has_the_focus_keeps_the_match() {
    let (mut view, _dir) = standing(false);
    step(&mut view, OPEN_DIR);
    let (width, height) = (70, 18);
    send(&mut view, Event::Resize(Size { width, height }));
    view.turn().unwrap();
    step(&mut view, Key("esc"));
    assert_eq!(offset(&mut view), match_at(&document(), ON));
}

#[test]
fn in_the_cursor_mode_the_directory_pane_by_keys_keeps_the_match() {
    assert_the_match_is_kept(true, &DIR_BY_KEY);
}

#[test]
fn in_the_cursor_mode_the_directory_pane_by_commands_keeps_the_match() {
    assert_the_match_is_kept(true, &DIR_BY_COMMAND);
}

/// `t` is a motion of the cursor mode (till), so the contents are opened
/// by commands there.
#[test]
fn in_the_cursor_mode_the_contents_keep_the_match() {
    const OPEN: Step = Command("pane.open", r#"{"name":"toc"}"#);
    const NEXT: Step = Command("pane.focus", r#"{"direction":"next"}"#);
    assert_the_match_is_kept(
        true,
        &[
            ("open, esc", &[OPEN], &[Key("esc")]),
            ("open, enter", &[OPEN], &[Key("enter")]),
            ("open, focus document", &[OPEN], &[TO_DOCUMENT]),
            ("open, close", &[OPEN], &[Command("pane.close", r"{}")]),
            ("open, pick", &[OPEN], &[Command("pane.pick", r"{}")]),
            (
                "toggle, toggle",
                &[Command("pane.toggle", r#"{"name":"toc"}"#)],
                &[Command("pane.toggle", r#"{"name":"toc"}"#)],
            ),
            (
                "focus next, next",
                &[
                    Command("pane.open", r#"{"name":"toc","focus":false}"#),
                    NEXT,
                ],
                &[NEXT],
            ),
        ],
    );
}

#[test]
fn in_the_cursor_mode_the_history_keeps_the_match() {
    const OPEN: Step = Command("pane.open", r#"{"name":"history"}"#);
    assert_the_match_is_kept(
        true,
        &[
            ("g h, esc", &[Key("g"), Key("h")], &[Key("esc")]),
            ("g h, g h", &[Key("g"), Key("h")], &[Key("g"), Key("h")]),
            ("open, enter on where it is", &[OPEN], &[Key("enter")]),
            ("open, focus document", &[OPEN], &[TO_DOCUMENT]),
            ("open, close", &[OPEN], &[Command("pane.close", r"{}")]),
            (
                "click on an entry, click on the match's line",
                &[
                    Command("pane.open", r#"{"name":"history","focus":false}"#),
                    ClickEntry,
                ],
                &[Click("alpha")],
            ),
        ],
    );
}

#[test]
fn in_the_cursor_mode_the_results_pane_keeps_the_match() {
    const OPEN: Step = Command("pane.open", r#"{"name":"results"}"#);
    assert_the_match_is_kept(
        true,
        &[
            ("open, esc", &[OPEN], &[Key("esc")]),
            ("open, close", &[OPEN], &[Command("pane.close", r"{}")]),
        ],
    );
}

#[test]
fn in_the_cursor_mode_a_reload_behind_a_pane_keeps_the_match() {
    assert_a_reload_keeps_the_match(true, &["toc", "history"]);
}

/// The history pane's pick goes elsewhere, a jump, and going forward
/// again is to the match.
#[test]
fn in_the_cursor_mode_the_history_left_for_an_entry_keeps_the_match() {
    let text = document();
    let (mut view, dir) = selecting(&text, "a.md", WIDTH, HEIGHT);
    for name in ["other.md", "a.md"] {
        ok(
            &mut view,
            "nav.goto",
            json!({ "path": dir.path().join(name) }),
        );
    }
    ok(&mut view, "view.column", json!({ "enabled": true }));
    search(&mut view, "word");
    key(&mut view, "n");
    key(&mut view, "n");
    assert_eq!(offset(&mut view), match_at(&text, ON), "the fixture");
    for name in ["g", "h", "k", "enter"] {
        key(&mut view, name);
    }
    assert_ne!(offset(&mut view), match_at(&text, ON), "the fixture: left");
    ok(&mut view, "nav.forward", json!({}));
    assert_eq!(offset(&mut view), match_at(&text, ON));
}
