//! Search and copy with the cursor on a drawn diagram (markdown 6,
//! mermaid-diagrams). What they show and give of one is a later story's
//! (mermaid-source): here they fail at nothing and leave the view whole.

mod draw_common;
mod mouse_select_common;

use draw_common::{AB, fenced, frame_of, frames, mouse_common, settle};
use mouse_common::*;
use mouse_select_common::selecting;
use serde_json::json;

#[test]
fn a_match_and_a_copy_inside_a_drawing_do_not_break_the_view() {
    let text = format!("before\n\n{}\nAlpha after\n", fenced(AB));
    let (mut view, _dir) = selecting(&text, "doc.md", 80, 60);
    let view = &mut view;
    settle(view);
    let frame = [frame_of(AB, 80)];
    assert_eq!(frames(view), frame);
    ok(view, "search.start", json!({"pattern": "Alpha"}));
    assert_eq!(frames(view), frame, "at the match in the source");
    ok(view, "search.next", json!({}));
    assert_eq!(cursor(view), 8, "the match under the diagram");
    ok(view, "search.prev", json!({}));
    let on = cursor(view);
    assert!((3..=6).contains(&on), "a line of the diagram: {on}");
    ok(view, "sel.yank", json!({"target": "line"}));
    for mode in ["line", "char"] {
        ok(view, "sel.start", json!({"mode": mode}));
        key(view, "j");
        key(view, "k");
        ok(view, "sel.get", json!({}));
        assert_eq!(frames(view), frame, "selecting by {mode}");
        ok(view, "sel.yank", json!({"target": "selection"}));
    }
    assert_eq!(frames(view), frame);
}
