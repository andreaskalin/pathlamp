//! Ways back and a reload that keep a place on a further row of a wrapped
//! record, and go on to do so when the row says another source line.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

#[test]
fn the_way_back_shows_the_row_that_was_left() {
    let (mut view, _dir) = viewer();
    for word in ["line04", "line12", "line20"] {
        down_to(&mut view, word);
        let before = shown(&mut view);
        let line = status_line(&mut view);
        jump_away(&mut view);
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(shown(&mut view), before, "{word}");
        assert_eq!(status_line(&mut view), line, "{word}");
    }
}

/// The row need not be one that a source line starts.
#[test]
fn the_way_back_shows_any_row_of_the_record() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line04");
    for _ in 0..8 {
        key(&mut view, "j");
        let before = shown(&mut view);
        jump_away(&mut view);
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(shown(&mut view), before);
    }
}

/// The session is at the match while the cursor is on rows of its line; the
/// row that was left is what counts.
#[test]
fn the_way_back_at_another_width_is_not_to_a_match_further_down() {
    for (name, text) in [("one-line.csv", one_line()), ("t.md", markdown())] {
        let (mut view, _dir) = wrapped(name, &text);
        ok(&mut view, "search.start", json!({"pattern": "line16"}));
        while !cursor_words(&mut view).starts_with("line08") {
            key(&mut view, "k");
        }
        jump_away(&mut view);
        resize(&mut view, 26);
        ok(&mut view, "nav.back", json!({}));
        let words = cursor_words(&mut view);
        assert!(words.contains("line08"), "{name}: {words}");
    }
}

#[test]
fn a_reload_with_lines_added_in_the_record_keeps_the_text() {
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line12");
    let more = text().replacen("line02", "new00 new\nnew01 new\nline02", 1);
    reload(&mut view, &more);
    let words = cursor_words(&mut view);
    assert!(words.contains("line12"), "{words}");
}
