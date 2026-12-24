//! The session's place in its line holds until the cursor leaves the line
//! (panes-keep-match, release 2): the ways out of the cursor mode and of
//! the directory pane that `panes_keep_match.rs` and
//! `cursor_mode_end_told.rs` do not have.

mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;
mod resize_match_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use prompt_keeps_column_common::place;
use resize_match_common::{Then, offset, resize};
use serde_json::{Value, json};

/// The commands `view` has run, one request each.
fn all(view: &mut EventLoop, commands: &[(&str, Value)]) {
    for (method, params) in commands {
        ok(view, method, params.clone());
    }
}

/// The line the view says the cursor is on.
fn line_shown(view: &mut EventLoop) -> Value {
    ok(view, "view.info", json!({}))["cursor"].clone()
}

/// A table's divider draws no character: the cursor mode is at the start
/// of its line there, and the row shows the header's line too.
#[test]
fn the_view_and_the_session_agree_on_a_tables_divider_when_the_mode_has_ended() {
    let table = format!(
        "# T\n\n| a | b |\n| --- | --- |\n| c | d |\n\n{}",
        "text\n\n".repeat(20)
    );
    let open = |name: &str| ("pane.open", json!({ "name": name }));
    let ways = [
        vec![("view.column", json!({ "enabled": false }))],
        vec![open("toc")],
        vec![open("dir"), ("pane.close", json!({ "name": "dir" }))],
    ];
    for way in ways {
        let (mut view, _dir) = selecting(&table, "a.md", 40, 12);
        ok(&mut view, "view.column", json!({ "enabled": true }));
        let mut lines = Vec::new();
        for _ in 0..12 {
            ok(
                &mut view,
                "view.scroll",
                json!({ "unit": "line", "count": 1 }),
            );
            lines.push(line_shown(&mut view));
            if place(&mut view)["line"] == 4 {
                break;
            }
        }
        assert_eq!(place(&mut view)["line"], 4, "the fixture: {lines:?}");
        all(&mut view, &way);
        assert_eq!(line_shown(&mut view), place(&mut view)["line"], "{way:?}");
        assert_eq!(place(&mut view)["line"], 4, "{way:?}");
        resize(&mut view, (60, 14), Then::Command);
        let (shown, told) = (line_shown(&mut view), place(&mut view)["line"].clone());
        assert_eq!((shown, told), (json!(4), json!(4)), "resized, {way:?}");
    }
}

/// A row of joined lines shows several: the one the mode was on stays.
#[test]
fn the_mode_ended_in_joined_lines_leaves_the_session_on_the_character() {
    let text = "first words here\nsecond line words\nthird line words here\n";
    let ways = [
        ("view.column", json!({ "enabled": false })),
        ("pane.open", json!({ "name": "toc" })),
        ("prompt.open", json!({ "kind": "command" })),
    ];
    for way in ways {
        let (mut view, _dir) = selecting(text, "a.md", 70, 12);
        ok(&mut view, "view.cursor", json!({ "line": 3, "col": 7 }));
        let before = offset(&mut view);
        assert_eq!(before, text.find("line words here").unwrap(), "the fixture");
        all(&mut view, std::slice::from_ref(&way));
        assert_eq!(offset(&mut view), before, "{way:?}");
        assert_eq!(line_shown(&mut view), 3, "{way:?}");
    }
}

/// As in vim after `y` (`copy_place.rs`).
#[test]
fn a_copy_that_ends_the_mode_leaves_the_session_at_the_start_of_the_selection() {
    let (mut view, _dir) = selecting("one two three\n", "a.txt", 40, 12);
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 5 }));
    ok(&mut view, "sel.start", json!({ "mode": "char" }));
    let next = json!({ "target": "word", "direction": "next" });
    ok(&mut view, "view.goto", next);
    let before = offset(&mut view);
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    assert_eq!((before, offset(&mut view)), (8, 4));
}

/// A search begun in the mode, which a script turns off while the pattern
/// is typed: Escape is back at the character.
#[test]
fn escape_from_a_search_is_on_the_character_when_the_mode_was_turned_off() {
    let (mut view, _dir) = selecting("one two three\n\nfour two\n", "a.txt", 40, 12);
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 9 }));
    for name in ["/", "t", "w"] {
        key(&mut view, name);
    }
    ok(&mut view, "view.column", json!({ "enabled": false }));
    key(&mut view, "esc");
    assert_eq!(offset(&mut view), 8);
}

/// A script says where in its line the session is, and the directory pane
/// takes the focus and gives it back.
#[test]
fn the_directory_pane_keeps_the_place_a_script_told() {
    for mode in [false, true] {
        let (mut view, _dir) = selecting("one two three\n\nfour\n", "a.txt", 60, 12);
        ok(&mut view, "view.column", json!({ "enabled": mode }));
        ok(&mut view, "nav.update", json!({ "offset": 4 }));
        ok(&mut view, "pane.open", json!({ "name": "dir" }));
        ok(&mut view, "pane.close", json!({ "name": "dir" }));
        assert_eq!(offset(&mut view), 4, "cursor mode {mode}");
    }
}

/// A wider screen takes back what the text was scrolled sideways while the
/// directory pane has the focus: the cursor is on its line all the same.
#[test]
fn the_directory_pane_keeps_the_place_when_the_text_is_scrolled_meanwhile() {
    let text = format!("{}word tail\n\nend\n", "filler ".repeat(12));
    let (mut view, _dir) = selecting(&text, "a.txt", 60, 12);
    resize_match_common::search(&mut view, "word");
    ok(&mut view, "view.hscroll", json!({ "count": 40 }));
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    resize(&mut view, (200, 12), Then::Command);
    ok(&mut view, "pane.close", json!({ "name": "dir" }));
    assert_eq!(offset(&mut view), text.find("word").unwrap());
}

/// The panes make the text so narrow that the row breaks at the space the
/// cursor mode is on, which is not drawn then.
#[test]
fn the_directory_pane_keeps_a_character_that_is_not_drawn_beside_it() {
    let text = "Some filler word text goes on\n\nend\n";
    let (mut view, _dir) = selecting(text, "a.md", 50, 12);
    ok(
        &mut view,
        "pane.open",
        json!({ "name": "toc", "focus": false }),
    );
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 5 }));
    assert_eq!(offset(&mut view), 4, "the fixture");
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    ok(&mut view, "pane.focus", json!({ "name": "document" }));
    assert_eq!(offset(&mut view), 4);
}

/// A column cursor turned on while a pane has the focus is no mode yet, and
/// the directory pane ends it on the way back, in another layout.
#[test]
fn the_directory_pane_keeps_the_place_under_a_column_cursor_that_was_no_mode() {
    let text = format!(
        "{}one two three\n\nend\n",
        "Some words that take several rows of a narrow screen.\n\n".repeat(12)
    );
    let at = text.find("two").unwrap();
    let (mut view, _dir) = selecting(&text, "a.md", 60, 12);
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 25 }),
    );
    ok(&mut view, "pane.open", json!({ "name": "history" }));
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "nav.update", json!({ "offset": at }));
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    ok(&mut view, "pane.close", json!({}));
    assert_eq!(offset(&mut view), at);
}

/// The session is where the mode was left, so nothing is said of the start
/// of the line there.
#[test]
fn no_name_where_the_mode_was_left_is_not_said_of_the_start_of_the_line() {
    let (mut view, _dir) = selecting("fn alpha() {}\n", "a.rs", 200, 12);
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 13 }));
    ok(&mut view, "view.column", json!({ "enabled": false }));
    key(&mut view, "g");
    key(&mut view, "d");
    let status = screen(&mut view).last().unwrap().clone();
    assert!(status.contains("no identifier at the position"), "{status}");
}
