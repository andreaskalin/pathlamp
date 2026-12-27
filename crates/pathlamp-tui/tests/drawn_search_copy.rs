//! Search and copy with the cursor on a diagram (markdown 6): a search shows
//! the source of the one it leads to until it is cleared (mermaid-source), a
//! copy is of that source, and with the cursor on the drawing it is of the
//! whole block (mermaid-copy).

mod draw_common;
mod drawn_search_common;
mod mouse_select_common;

use draw_common::{AB, fenced, frame_of, frames, mouse_common, settle};
use drawn_search_common::source_of;
use mouse_common::*;
use mouse_select_common::{copied, selecting};
use serde_json::json;

#[test]
fn a_match_and_a_copy_inside_a_drawing_do_not_break_the_view() {
    let text = format!("before\n\n{}\nAlpha after\n", fenced(AB));
    let (mut view, _dir) = selecting(&text, "doc.md", 80, 60);
    let view = &mut view;
    settle(view);
    let frame = [frame_of(AB, 80)];
    assert_eq!(frames(view), frame);
    let source = [source_of(AB, 80)];
    ok(view, "search.start", json!({"pattern": "Alpha"}));
    assert_eq!(frames(view), source, "at the match in the source");
    ok(view, "search.next", json!({}));
    assert_eq!(cursor(view), 8, "the match under the diagram");
    assert_eq!(frames(view), source, "with the search elsewhere");
    ok(view, "search.prev", json!({}));
    assert_eq!(cursor(view), 5, "the line of the match");
    ok(view, "sel.yank", json!({"target": "line"}));
    let line = "    a[Alpha] --> b[Beta]".to_owned();
    assert_eq!(copied().last(), Some(&line), "a line of the code");
    ok(view, "search.clear", json!({}));
    assert_eq!(frames(view), frame, "drawn again");
    let on = cursor(view);
    assert!((3..=6).contains(&on), "a line of the diagram: {on}");
    ok(view, "sel.yank", json!({"target": "line"}));
    let block = fenced(AB).trim_end().to_owned();
    assert_eq!(copied().last(), Some(&block), "the block");
    for (mode, expected) in [("line", fenced(AB)), ("char", block)] {
        ok(view, "sel.start", json!({"mode": mode}));
        key(view, "j");
        key(view, "k");
        let got = ok(view, "sel.get", json!({}));
        assert_eq!(got["text"], expected, "selecting by {mode}");
        assert_eq!(frames(view), frame, "selecting by {mode}");
        ok(view, "sel.yank", json!({"target": "selection"}));
        assert_eq!(copied().last(), Some(&expected), "selecting by {mode}");
    }
    assert_eq!(frames(view), frame);
}
