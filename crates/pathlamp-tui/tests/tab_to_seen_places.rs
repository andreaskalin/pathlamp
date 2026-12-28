//! `tab` on a link beside the screen where the cursor is far from the link's
//! first cell (tab-selects-what-is-seen, release 5).

mod less_links_common;
mod no_watch;
mod tab_to_seen_common;

use less_links_common::{ok, opened};
use serde_json::json;
use tab_to_seen_common::*;

/// The lines of a scrolled list wrap again when it is back at the left edge.
/// The cursor's character is then rows below the start of the entry, and
/// would be on the first row of the screen, as it was before.
#[test]
fn an_entry_that_wraps_again_is_shown_from_its_first_row() {
    let long = "w".repeat(152);
    let rest = format!("x Delta {long}\n").repeat(8);
    let text = format!("x Alpha {long}\nx Bravo {}\n{rest}", "v".repeat(100));
    let (mut view, _tmp) = opened("lines.txt", &text, "less");
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": "x", "mode": "regex" }),
    );
    assert!(sideways(&mut view, 1000) > 108, "premise: right of `Bravo`");
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 2 }),
    );
    ok(&mut view, "view.cursor", json!({ "line": 2, "col": 105 }));
    assert_eq!(info(&mut view)["top"], 1, "premise");
    next(&mut view);
    let shown = selected(&mut view).0;
    assert!(shown.starts_with("x Bravo"), "{shown:?}");
}
