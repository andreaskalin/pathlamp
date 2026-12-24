//! What is right already of a resize after a search (resize-keeps-match,
//! release 2): the cursor mode, and what the session is still to be told.
//! `resize_keeps_match.rs` has what is not.

mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use mouse_select_common::*;
use resize_match_common::*;
use serde_json::json;

#[test]
fn in_the_cursor_mode_a_resize_keeps_the_match_and_n_goes_on_from_it() {
    let text = text();
    for size in SIZES {
        for then in [Then::Job, Then::Command] {
            for (step, wanted) in [("n", 3), ("N", 1)] {
                let (mut view, _dir) = on_match(&text, "a.txt", true, 2);
                resize(&mut view, size, then);
                let context = format!("{step}, {size:?}, {then:?}");
                assert_eq!(offset(&mut view), match_at(&text, 2), "{context}");
                key(&mut view, step);
                assert_eq!(offset(&mut view), match_at(&text, wanted), "{context}");
            }
        }
    }
}

/// The place in the line stays, but the session hears of the new top.
#[test]
fn the_session_is_told_the_top_line_of_the_new_size() {
    let text = text();
    for cursor_mode in [false, true] {
        let (mut view, _dir) = on_match(&text, "a.txt", cursor_mode, 2);
        resize(&mut view, (40, 16), Then::Job);
        assert_eq!(told_top(&mut view), json!(19), "cursor mode {cursor_mode}");
    }
}

/// A motion to another line is told as before: the start of the line.
#[test]
fn a_motion_after_a_resize_leaves_the_match() {
    let text = text();
    let (mut view, _dir) = on_match(&text, "a.txt", false, 5);
    resize(&mut view, (40, 16), Then::Job);
    key(&mut view, "j");
    let line_29 = text.find("filler 29").unwrap();
    assert_eq!(offset(&mut view), line_29);
}

/// A resize that leaves the line at the top moves nothing at all.
#[test]
fn a_resize_that_keeps_the_top_line_keeps_the_match() {
    let text = text();
    let (mut view, _dir) = on_match(&text, "a.txt", false, 0);
    resize(&mut view, (40, 16), Then::Job);
    assert_eq!(offset(&mut view), match_at(&text, 0));
}
