//! Edges of where a copy that ends the cursor mode leaves the reader
//! (`copy_place.rs`; panes-keep-match, release 2).

mod copy_place_common;
mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use copy_place_common::*;
use mouse_select_common::*;
use resize_match_common::offset;
use serde_json::{Value, json};

/// The column of the cursor in a selection by rows is not in it.
#[test]
fn a_selection_of_rows_with_the_cursor_on_its_first_keeps_the_column() {
    for keys in [&["V", "k"][..], &["V"][..]] {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        at(&mut view, WORDS, "words");
        presses_of(&mut view, keys);
        let before = offset(&mut view);
        key(&mut view, "y");
        assert_eq!(offset(&mut view), before, "{keys:?}");
    }
}

/// A drag leaves the column cursor where it was, also one made backward.
#[test]
fn a_drag_backward_in_the_mode_is_left_at_its_start() {
    let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
    at(&mut view, WORDS, "last");
    let to = cell_of(&mut view, "two three", 0);
    let from = cell_of(&mut view, "two three", 4);
    drag(&mut view, from, to);
    key(&mut view, "y");
    assert_eq!(copied(), ["two t"], "the fixture");
    assert_eq!(offset(&mut view), offset_of(WORDS, "two three"));
}

#[test]
fn a_copy_that_is_refused_moves_nothing() {
    let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
    at(&mut view, WORDS, "beta");
    presses_of(&mut view, &["v", "w"]);
    let before = offset(&mut view);
    refuse_copies(true);
    key(&mut view, "y");
    assert_eq!(offset(&mut view), before);
    assert!(selected(&mut view).is_some(), "the selection stands");
}

/// A script's selection below the screen is shown as one above it is.
#[test]
fn a_selection_below_the_screen_is_shown_and_no_history_entry_is_made() {
    let text = many_lines();
    let (mut view, _dir) = selecting(&text, "a.txt", 60, 12);
    at(&mut view, &text, "row 3 ");
    let entries = |view: &mut pathlamp_tui::EventLoop| -> Value {
        ok(view, "nav.history", json!({}))["entries"].clone()
    };
    let before = entries(&mut view).as_array().unwrap().len();
    let start = offset_of(&text, "row 40") + 4;
    let range = json!({ "start": { "offset": start }, "end": { "offset": start + 6 } });
    ok(&mut view, "sel.set", json!({ "range": range }));
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    assert_eq!(offset(&mut view), start);
    let shown = screen(&mut view);
    assert!(
        shown.iter().any(|row| row.contains("row 40 ")),
        "{shown:#?}"
    );
    assert_eq!(entries(&mut view).as_array().unwrap().len(), before);
}

/// An empty line draws nothing; the first of a heading's row is its mark.
#[test]
fn a_selection_that_starts_where_nothing_is_drawn_is_left_on_its_line() {
    let text = "```\nalpha\n\nbeta gamma\n```\n\n# Head line\n\nend\n";
    for (line, keys) in [(3, &["v", "j"][..]), (7, &["V", "j"][..])] {
        let (mut view, _dir) = selecting(text, "a.md", 60, 14);
        ok(&mut view, "view.cursor", json!({ "line": line, "col": 1 }));
        presses_of(&mut view, keys);
        key(&mut view, "y");
        let info = ok(&mut view, "session.info", json!({}));
        assert_eq!(info["location"]["pos"]["line"], line, "{keys:?}");
        assert_eq!(cursor(&mut view), line, "the view, {keys:?}");
    }
}

/// In the record view the start is a value's character.
#[test]
fn a_copy_in_the_record_view_is_left_at_the_start_of_the_selection() {
    let text = "| name | town |\n| --- | --- |\n| alma berg | visby stad |\n";
    let (mut view, _dir) = selecting(text, "a.md", 60, 14);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    ok(&mut view, "view.column", json!({ "enabled": true }));
    presses_of(&mut view, &["w", "v", "j", "y"]);
    assert_eq!(offset(&mut view), offset_of(text, "berg"), "{:?}", copied());
}
