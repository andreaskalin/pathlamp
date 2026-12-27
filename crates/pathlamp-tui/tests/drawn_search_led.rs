//! Only the match of a search opens a drawn diagram (markdown 6,
//! mermaid-source), and once: not the place the reader has gone to since,
//! whatever has the view look again.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use serde_json::json;

const WHOLE: u16 = 140;

/// The search ends in a paragraph, the cursor goes on into a diagram, and
/// then the file is reloaded.
#[test]
fn a_reload_with_the_cursor_on_a_diagram_leaves_it_drawn() {
    let text = two();
    for on in [false, true] {
        for by_key in [false, true] {
            for new in [
                text.clone(),
                format!("{text}more\n"),
                format!("new\n\n{text}"),
            ] {
                let what = format!("the cursor mode {on}, by key {by_key}");
                let mut v = sized(&text, 60, WHOLE);
                let view = &mut v.view;
                key(view, "/");
                typed(view, "paragraph 11");
                key(view, "enter");
                cursor_mode(view, on);
                if by_key {
                    for _ in 0..4 {
                        key(view, "j");
                    }
                } else {
                    ok(view, "view.cursor", json!({"line": 27}));
                }
                assert!((25..=28).contains(&cursor(view)), "{what}: the premise");
                reload(&mut v, &new);
                settle(&mut v.view);
                assert_eq!(
                    frames(&mut v.view),
                    [frame_of(AB, 60), frame_of(CD, 60)],
                    "{what}"
                );
            }
        }
    }
}
