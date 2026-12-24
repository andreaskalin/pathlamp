//! A scroll that leaves the cursor on its line leaves the session on the
//! match of the search, with the cursor mode off, as in vim
//! (resize-keeps-match, release 2).

mod mouse_common;
mod mouse_select_common;
mod resize_match_common;

use mouse_select_common::*;
use resize_match_common::*;
use serde_json::json;

#[test]
fn a_scroll_that_leaves_the_cursor_on_its_line_keeps_the_match() {
    let text = text();
    let (mut view, _dir) = on_match(&text, "a.txt", false, 2);
    let top = told_top(&mut view);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": -1 }),
    );
    assert_ne!(told_top(&mut view), top, "the fixture: it scrolled");
    assert_eq!(offset(&mut view), match_at(&text, 2));
    key(&mut view, "n");
    assert_eq!(offset(&mut view), match_at(&text, 3));
}
