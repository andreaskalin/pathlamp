//! What `search.clear` leaves alone (markdown 6, mermaid-source): the screen
//! where no block is open, in any document, and the place in a drawing that
//! was open, for the prompt that is opened there next.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use serde_json::json;

/// Wide lines scrolled to the right, in a window that was made wider since: the
/// scroll is less than the reader chose, as far as the lines reach.
#[test]
fn a_clear_with_no_block_open_leaves_the_sideways_scroll() {
    let lines: String = (10..40)
        .map(|n| format!("line {n} {}\n", "0123456789".repeat(9)))
        .collect();
    let text = format!("```text\n{lines}```\n\n{}", fenced(AB));
    for by_key in [false, true] {
        let mut v = sized(&text, 60, 20);
        let view = &mut v.view;
        ok(view, "view.wrap", json!({"enabled": false}));
        ok(view, "view.hscroll", json!({"count": 30}));
        assert_eq!(info(view)["hscroll"], 30, "the premise");
        resize(view, 90, 20);
        settle(view);
        let before = all(view);
        assert!(
            before["view"]["hscroll"].as_u64().unwrap() < 30,
            "the premise"
        );
        if by_key {
            key(view, "esc");
        } else {
            run(view, "search.clear");
        }
        assert_eq!(all(view), before, "by key: {by_key}");
    }
}
