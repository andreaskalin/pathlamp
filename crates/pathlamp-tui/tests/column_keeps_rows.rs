//! `view.column` leaves no row of the screen blank while there is text
//! (release 2, cursor-mode-end-told): after a search and in one very long
//! line that is chopped, of several pieces.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

const WIDTH: u16 = 20;
const HEIGHT: u16 = 10;

/// The text of the story's case: a long line, an empty one and a longer
/// one, which the layout cuts into pieces.
fn text() -> String {
    let words = "lorem ipsum dolor sit amet, consectetur adipiscing elit ";
    format!("L1x {}\n\nL3x {}", words.repeat(1463), words.repeat(2926))
}

/// The rows of the document.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    rows
}

#[test]
fn view_column_after_a_search_leaves_no_blank_row() {
    let text = text();
    let mut blank = Vec::new();
    for wrapped in [true, false] {
        for numbered in [false, true] {
            let (mut view, _dir) = selecting(&text, "wrap.txt", WIDTH, HEIGHT);
            if numbered {
                toggle(&mut view, "view.line_numbers");
            }
            ok(
                &mut view,
                "search.start",
                json!({ "pattern": "L3x", "direction": "backward" }),
            );
            ok(&mut view, "view.wrap", json!({ "enabled": wrapped }));
            let before = rows(&mut view);
            assert!(before.iter().all(|row| !row.is_empty()), "{before:#?}");
            ok(&mut view, "view.column", json!({ "enabled": true }));
            let after: Value = json!(rows(&mut view));
            if after != json!(before) {
                blank.push(format!("wrapped {wrapped}, numbered {numbered}: {after}"));
            }
        }
    }
    assert!(blank.is_empty(), "{}", blank.join("\n"));
}
