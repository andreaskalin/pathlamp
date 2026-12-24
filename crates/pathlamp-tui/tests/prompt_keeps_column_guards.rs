//! What is right already around Escape from a prompt and the session's
//! column (release 2, command-prompt-keeps-column).

mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;

use mouse_select_common::*;
use prompt_keeps_column_common::*;
use serde_json::{Value, json};

#[test]
fn escape_from_the_project_prompt_leaves_the_place_outside_the_cursor_mode() {
    for typed in ["", "zz"] {
        let (mut view, _dir) = on_second_match(false);
        let before = place(&mut view);
        ok(&mut view, "prompt.open", json!({ "kind": "project" }));
        type_in(&mut view, typed);
        key(&mut view, "esc");
        assert_eq!(place(&mut view), before, "{typed:?}");
    }
}

#[test]
fn a_prompt_given_up_leaves_the_history() {
    for column in [false, true] {
        for way in WAYS {
            let (mut view, _dir) = on_second_match(column);
            let entries = |history: Value| history["entries"].as_array().unwrap().len();
            let before = entries(ok(&mut view, "nav.history", json!({})));
            open(&mut view, way);
            key(&mut view, "esc");
            let after = entries(ok(&mut view, "nav.history", json!({})));
            assert_eq!(after, before, "{way}, column {column}");
        }
    }
}

#[test]
fn the_screen_after_escape_is_the_one_before_with_whole_lines_at_the_top() {
    for column in [false, true] {
        for way in WAYS {
            let (mut view, _dir) = on_second_match(column);
            let words = |view: &mut _| document_rows(view);
            let before = words(&mut view);
            open(&mut view, way);
            key(&mut view, "esc");
            assert_eq!(words(&mut view), before, "{way}, column {column}");
        }
    }
}

#[test]
fn after_a_reload_that_changed_the_line_the_place_is_as_without_a_prompt() {
    let changed = [
        TEXT.replace("a zz bb zz cc zz", "a zz bb qqqq zz cc zz"),
        TEXT.replace("a zz bb zz cc zz", "another line altogether"),
    ];
    both_modes(|column| {
        for text in &changed {
            assert_as_without_a_prompt(
                || on_second_match(column),
                |view, dir| reload(view, dir, text),
                |view| json!([place(view), stepped(view, &["n"])]),
            );
        }
    });
}
