//! What is right already when the focus goes to a pane and comes back
//! after a search (panes-keep-match, release 2): the panes that are no
//! jump with the cursor mode off, the ways back that are the history's,
//! and the entries that go elsewhere.

mod mouse_common;
mod mouse_select_common;
mod panes_match_common;
mod resize_match_common;

use mouse_select_common::*;
use panes_match_common::*;
use pathlamp_tui::{Event, Size};
use resize_match_common::*;
use serde_json::json;

const TO_DOCUMENT: Step = Command("pane.focus", r#"{"name":"document"}"#);
const CLOSE: Step = Command("pane.close", r"{}");

#[test]
fn the_contents_keep_the_match() {
    const OPEN: Step = Command("pane.open", r#"{"name":"toc"}"#);
    assert_the_match_is_kept(
        false,
        &[
            ("t esc", &[Key("t")], &[Key("esc")]),
            ("t enter", &[Key("t")], &[Key("enter")]),
            ("t t", &[Key("t")], &[Key("t")]),
            ("T w w", &[Key("T"), Key("w")], &[Key("w")]),
            ("open, focus document", &[OPEN], &[TO_DOCUMENT]),
            ("open, close", &[OPEN], &[CLOSE]),
            ("open, pick", &[OPEN], &[Command("pane.pick", r"{}")]),
            ("click on the match's line", &[OPEN], &[Click("alpha")]),
        ],
    );
}

#[test]
fn the_history_keeps_the_match() {
    const OPEN: Step = Command("pane.open", r#"{"name":"history"}"#);
    assert_the_match_is_kept(
        false,
        &[
            ("g h, esc", &[Key("g"), Key("h")], &[Key("esc")]),
            ("g h, g h", &[Key("g"), Key("h")], &[Key("g"), Key("h")]),
            ("g h, w", &[Key("g"), Key("h")], &[Key("w")]),
            ("open, enter on where it is", &[OPEN], &[Key("enter")]),
            ("open, focus document", &[OPEN], &[TO_DOCUMENT]),
            ("open, close", &[OPEN], &[CLOSE]),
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
fn the_results_pane_keeps_the_match() {
    const OPEN: Step = Command("pane.open", r#"{"name":"results"}"#);
    assert_the_match_is_kept(
        false,
        &[
            ("open, esc", &[OPEN], &[Key("esc")]),
            ("open, close", &[OPEN], &[CLOSE]),
        ],
    );
}

#[test]
fn a_reload_behind_the_contents_or_the_history_keeps_the_match() {
    assert_a_reload_keeps_the_match(false, &["toc", "history"]);
}

#[test]
fn a_resize_behind_the_contents_or_the_history_keeps_the_match() {
    for pane in ["toc", "history"] {
        let (mut view, _dir) = standing(false);
        ok(&mut view, "pane.open", json!({ "name": pane }));
        let (width, height) = (70, 18);
        send(&mut view, Event::Resize(Size { width, height }));
        view.turn().unwrap();
        step(&mut view, CLOSE);
        assert_eq!(offset(&mut view), match_at(&document(), ON), "{pane}");
    }
}

#[test]
fn back_from_the_directory_pane_is_to_the_match() {
    for cursor_mode in [false, true] {
        let (mut view, _dir) = standing(cursor_mode);
        key(&mut view, "-");
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(focus(&mut view), "document", "{cursor_mode}");
        assert_eq!(
            offset(&mut view),
            match_at(&document(), ON),
            "{cursor_mode}"
        );
    }
}

/// Another file chosen in the directory pane is a jump there, and back
/// past the listing is to the match.
#[test]
fn a_file_chosen_in_the_directory_pane_is_gone_to_and_back_is_to_the_match() {
    for cursor_mode in [false, true] {
        let (mut view, dir) = standing(cursor_mode);
        std::fs::write(dir.path().join("b.md"), "# B\n").unwrap();
        for name in ["-", "j", "enter"] {
            key(&mut view, name);
        }
        assert_eq!(current(&mut view), "b.md", "the fixture");
        ok(&mut view, "nav.back", json!({}));
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(current(&mut view), "a.md", "{cursor_mode}");
        assert_eq!(
            offset(&mut view),
            match_at(&document(), ON),
            "{cursor_mode}"
        );
    }
}

#[test]
fn an_earlier_place_picked_in_the_history_is_gone_to_and_forward_is_to_the_match() {
    let text = document();
    let (mut view, dir) = selecting(&text, "a.md", WIDTH, HEIGHT);
    for name in ["other.md", "a.md"] {
        ok(
            &mut view,
            "nav.goto",
            json!({ "path": dir.path().join(name) }),
        );
    }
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

/// A heading chosen in the contents is a motion, not a jump of the
/// history: the reader is at it, and stays.
#[test]
fn a_heading_chosen_in_the_contents_is_gone_to() {
    let text = document();
    let heading = text.find("## Three").unwrap();
    for cursor_mode in [false, true] {
        let (mut view, _dir) = standing(cursor_mode);
        ok(&mut view, "pane.open", json!({ "name": "toc" }));
        key(&mut view, "j");
        key(&mut view, "enter");
        assert_eq!(focus(&mut view), "document", "{cursor_mode}");
        assert_eq!(offset(&mut view), heading, "{cursor_mode}");
    }
}

/// As documented: the cursor mode is on while the document has the focus,
/// and is left when a pane takes it. Flipping it then turns it on.
#[test]
fn a_pane_ends_the_cursor_mode() {
    for pane in ["toc", "dir", "history", "results"] {
        let (mut view, _dir) = standing(true);
        ok(&mut view, "pane.open", json!({ "name": pane }));
        step(&mut view, TO_DOCUMENT);
        let flipped = ok(&mut view, "view.column", json!({}));
        assert_eq!(flipped["enabled"], json!(true), "{pane}");
    }
}
