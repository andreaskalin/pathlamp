//! A reload that takes the line at the cursor away finds the heading
//! above it: the screen does not scroll when that is on it
//! (typed-place-after-resize, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use column_motions_common::*;
use mouse_common::key;
use mouse_select_common::selecting;
use reload_while_typing_common::{reload, type_keys};
use serde_json::json;
use typed_place_common::screen;

/// Paragraphs, a heading, three more, `line` and paragraphs again.
fn text(line: &str) -> String {
    let some = |from: usize, count: usize| -> String {
        (from..from + count)
            .map(|n| format!("paragraph {n}\n\n"))
            .collect()
    };
    let (above, between, below) = (some(1, 20), some(21, 3), some(30, 20));
    format!("{above}## Heading\n\n{between}{line}\n\n{below}")
}

fn assert_stays(typed: Option<&str>) {
    let (mut view, _tmp) = selecting(&text("the words at the cursor"), "a.md", 40, 24);
    column_on(&mut view);
    place(&mut view, 49, 5);
    if let Some(typed) = typed {
        key(&mut view, "/");
        type_keys(&mut view, typed);
    }
    let before = screen(&mut view);
    reload(&mut view, &text("ANOTHER"));
    let after = screen(&mut view);
    assert_eq!(after.at["line"], json!(41), "the fixture: the heading");
    assert_eq!(after.top, before.top, "the top row: {after:?}");
}

#[test]
fn a_place_lost_to_its_heading_does_not_scroll() {
    assert_stays(None);
}

#[test]
fn a_place_lost_to_its_heading_while_a_search_is_typed_does_not_scroll() {
    assert_stays(Some("nothere"));
}
