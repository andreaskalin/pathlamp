//! What pane-close-place must leave as it is, and the cases of it that
//! already hold: the cursor mode over a pane opened without the focus, a
//! resize with nothing opened, a file chosen in the pane, a heading
//! followed or a jump made with the pane open, the help's headings and
//! `nav.back` out of the help. The failing cases are in
//! `pane_close_place.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod pane_close_common;

use mouse_select_common::*;
use pane_close_common::*;
use serde_json::json;

#[test]
fn the_cursor_mode_survives_a_pane_opened_without_the_focus_and_the_column_is_given_back() {
    for md in FIXTURES {
        round_trip(md, Top::Line, true, None, WITHOUT_FOCUS, true);
    }
}

#[test]
fn the_cursor_mode_keeps_its_column_over_a_resize_with_a_pane_opened_without_the_focus() {
    for md in FIXTURES {
        round_trip(md, Top::Line, true, Some(22), WITHOUT_FOCUS, true);
        round_trip(md, Top::Line, true, Some(44), WITHOUT_FOCUS, true);
    }
}

#[test]
fn the_help_keeps_the_row_in_the_cursor_mode() {
    for md in FIXTURES {
        round_trip(md, Top::Line, true, None, F1_Q, false);
    }
}

#[test]
fn the_premise_the_help_is_shown_while_it_is_open() {
    let (mut view, _tmp) = prepared(false, Top::Line, false);
    f1(&mut view);
    assert!(in_help(&mut view), "f1 shows the help");
    q(&mut view);
    assert!(!in_help(&mut view), "q leaves it");
}

#[test]
fn a_file_chosen_in_the_pane_opens_at_its_top_and_two_steps_back_return_to_the_line_left() {
    for md in FIXTURES {
        let (mut view, _tmp) = prepared(md, Top::Line, false);
        let left = path_of(&mut view);
        dash(&mut view);
        key(&mut view, "j");
        key(&mut view, "enter");
        assert!(
            path_of(&mut view).ends_with("other.md"),
            "the file chosen is open ({}): {}",
            name(md),
            path_of(&mut view)
        );
        let opened = seen(&mut view);
        assert_eq!(
            (opened.line, opened.top),
            (1, 0),
            "at its top ({})",
            name(md)
        );
        assert!(
            opened.rows[0].contains("Other"),
            "its first row is on the screen ({}): {:?}",
            name(md),
            opened.rows
        );
        // The first step back is to the directory the pane made the
        // current document, the second to the file.
        ok(&mut view, "nav.back", json!({}));
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(path_of(&mut view), left, "back to the file ({})", name(md));
        assert_eq!(
            seen(&mut view).line,
            line_of_l(md),
            "back to the line left ({})",
            name(md)
        );
    }
}

#[test]
fn a_heading_followed_with_the_pane_open_goes_to_the_heading() {
    let (mut view, _tmp) = headed();
    open_without_focus(&mut view);
    let headings = outline_lines(&mut view);
    assert_eq!(headings, [1, 5, 9], "the premise: three headings");
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "heading", "direction": "next" }),
    );
    assert_eq!(seen(&mut view).line, 5, "the next heading is Two");
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "heading", "direction": "next" }),
    );
    assert_eq!(seen(&mut view).line, 9, "and then Three");
}

#[test]
fn a_jump_with_the_pane_open_goes_where_it_goes_and_back_returns() {
    let (mut view, _tmp) = headed();
    open_without_focus(&mut view);
    let path = path_of(&mut view);
    ok(&mut view, "nav.goto", json!({ "path": path, "line": 9 }));
    assert_eq!(seen(&mut view).line, 9, "the jump");
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(seen(&mut view).line, 1, "back to where it was left");
}

#[test]
fn a_heading_followed_in_the_help_goes_to_the_next_heading_of_the_help() {
    let (mut view, _tmp) = headed();
    f1(&mut view);
    assert!(in_help(&mut view), "the premise");
    let headings = outline_lines(&mut view);
    assert!(headings.len() >= 2, "the help has headings: {headings:?}");
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "heading", "direction": "next" }),
    );
    let first = seen(&mut view).line;
    assert_eq!(
        first, headings[0],
        "the first heading after the top of the help: {headings:?}"
    );
}

#[test]
fn back_leaves_the_help_for_the_line_it_was_opened_on() {
    let (mut view, _tmp) = headed();
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 5 }),
    );
    f1(&mut view);
    back_by_command(&mut view);
    assert!(!in_help(&mut view), "the help is left");
    assert_eq!(seen(&mut view).line, 5, "on the line it was opened on");
}

#[test]
fn a_resize_alone_keeps_the_text_on_its_row() {
    for md in FIXTURES {
        for top in [Top::Line, Top::Middle] {
            for width in [22, 44] {
                round_trip(
                    md,
                    top,
                    false,
                    Some(width),
                    (nothing, nothing, nothing),
                    false,
                );
            }
        }
    }
}
