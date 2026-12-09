//! The cursor mode in the status line: a word left of the mouse
//! indicator, `cursor` while the mode lasts, `select` once a selection
//! is anchored by characters, `lines` by lines, and none once the mode
//! is left. On a narrow terminal the mouse indicator gives way first,
//! then the word, and the position stays.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::{EventLoop, Viewing};
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::json;

const DOC: &str = "one two\n\nthree\n\nfive\n";

/// A viewer `width` columns wide whose status line shows `story.md` and
/// the position `1/5 0%`.
fn viewing(width: u16) -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(DOC, "doc.txt", width, 8);
    view.view_mut().set_path(Some("story.md".to_owned()));
    (view, tmp)
}

fn anchor(view: &mut EventLoop, mode: &str) {
    ok(view, "sel.start", json!({ "mode": mode }));
}

#[test]
fn the_mode_shows_cursor_then_select_and_neither_after_the_copy() {
    let (mut view, _tmp) = viewing(48);
    assert!(status(&mut view).ends_with("  mouse  1/5 0%"));
    assert!(!status(&mut view).contains("cursor"));

    key(&mut view, "v");
    assert_eq!(
        status(&mut view),
        " story.md                 cursor  mouse  1/5 0%"
    );

    key(&mut view, "v");
    assert_eq!(
        status(&mut view),
        " story.md                 select  mouse  1/5 0%"
    );

    key(&mut view, "y");
    let row = status(&mut view);
    assert!(row.ends_with("  mouse  1/5 0%"), "{row:?}");
    assert!(
        !row.contains("cursor") && !row.contains("select"),
        "{row:?}"
    );
}

#[test]
fn a_selection_by_lines_in_the_mode_shows_lines_and_esc_shows_nothing() {
    let (mut view, _tmp) = viewing(48);
    column_on(&mut view);
    anchor(&mut view, "line");
    assert_eq!(
        status(&mut view),
        " story.md                  lines  mouse  1/5 0%"
    );
    anchor(&mut view, "char");
    assert!(status(&mut view).contains("  select  mouse  1/5"));

    key(&mut view, "esc");
    let row = status(&mut view);
    assert_eq!(row, " story.md                         mouse  1/5 0%");
}

#[test]
fn a_selection_without_the_mode_shows_no_word() {
    let (mut view, _tmp) = viewing(48);
    // One the mouse made: `sel.start` would enter the mode (P48).
    set(&mut view, 0, 3);
    let row = status(&mut view);
    assert_eq!(row, " story.md                         mouse  1/5 0%");
}

#[test]
fn sel_start_from_the_document_enters_the_mode_and_shows_its_word() {
    let (mut view, _tmp) = viewing(48);
    anchor(&mut view, "line");
    let row = status(&mut view);
    assert_eq!(row, " story.md                  lines  mouse  1/5 0%");
    ok(&mut view, "sel.clear", json!({}));
    assert_eq!(
        status(&mut view),
        " story.md                 cursor  mouse  1/5 0%",
        "the mode stays without the selection"
    );
}

#[test]
fn a_column_cursor_that_is_not_the_mode_shows_no_word() {
    let (mut view, _tmp) = viewing(60);
    ok(&mut view, "pane.open", json!({ "name": "toc" }));
    column_on(&mut view);
    let row = status(&mut view);
    assert!(!row.contains("cursor"), "{row:?}");
    assert!(row.ends_with("  mouse  1/5 0%"), "{row:?}");
}

#[test]
fn the_word_stands_left_of_mouse_off_too() {
    let (mut view, _tmp) = viewing(48);
    column_on(&mut view);
    view.front_end_mut().set_virtual_mouse(false);
    ok(&mut view, "view.info", json!({}));
    assert!(status(&mut view).ends_with("  cursor  mouse off  1/5 0%"));
}

#[test]
fn on_a_narrow_terminal_the_mouse_indicator_goes_first_then_the_word() {
    let row = |width: u16| {
        let (mut view, _tmp) = viewing(width);
        column_on(&mut view);
        status(&mut view)
    };
    // 16 columns for the path, two between, `cursor  mouse`, two more
    // and the position with its margin.
    assert_eq!(row(40), " story.md         cursor  mouse  1/5 0%");
    for width in [39, 33] {
        let row = row(width);
        assert!(row.starts_with(" story.md  "), "{width}: {row:?}");
        assert!(row.ends_with("  cursor  1/5 0%"), "{width}: {row:?}");
        assert!(!row.contains("mouse"), "{width}: {row:?}");
        assert_eq!(row.chars().count(), usize::from(width) - 1, "{row:?}");
    }
    assert_eq!(row(32), " story.md                1/5 0%");
}

#[test]
fn a_message_that_would_be_cut_keeps_its_room_and_the_word_goes() {
    let (mut view, _tmp) = viewing(48);
    column_on(&mut view);
    view.view_mut()
        .set_message(Some("a message of length".to_owned()));
    let row = status(&mut view);
    assert!(row.contains("a message of length"), "{row:?}");
    assert!(!row.contains("mouse"), "{row:?}");
    assert!(row.ends_with("  cursor  1/5 0%"), "{row:?}");

    view.view_mut()
        .set_message(Some("a message of quite some length".to_owned()));
    let row = status(&mut view);
    assert!(row.contains("a message of quite some"), "{row:?}");
    assert!(row.ends_with(" 1/5 0%"), "{row:?}");
    assert!(!row.contains("cursor"), "{row:?}");
}
