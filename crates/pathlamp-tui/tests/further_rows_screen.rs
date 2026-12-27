//! What a scroll says of the top of the screen and of the cursor goes by the
//! source lines that the further rows of a record show.

mod further_rows_common;
mod mouse_common;
mod mouse_select_common;

use further_rows_common::*;
use mouse_select_common::*;
use serde_json::json;

/// What the row at the top of the screen draws in the second column.
fn top_words(view: &mut pathlamp_tui::EventLoop) -> String {
    words(&screen(view)[1]).to_owned()
}

#[test]
fn a_motion_answers_the_line_of_the_row_at_the_top() {
    let text = text();
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line04");
    for unit in ["line", "half_page", "page", "line"] {
        let step = json!({"unit": unit, "count": 1});
        let moved = ok(&mut view, "view.scroll", step);
        let words = top_words(&mut view);
        assert_eq!(number(&moved["line"]), line_drawn(&text, &words), "{unit}");
    }
}

#[test]
fn half_a_page_and_a_page_say_the_line_of_the_row() {
    let text = text();
    let (mut view, _dir) = viewer();
    down_to(&mut view, "line04");
    for keys in ["ctrl-d", "ctrl-f", "ctrl-b", "ctrl-u"] {
        press(&mut view, keys);
        let words = cursor_words(&mut view);
        assert_eq!(status_line(&mut view), line_drawn(&text, &words), "{keys}");
    }
}
