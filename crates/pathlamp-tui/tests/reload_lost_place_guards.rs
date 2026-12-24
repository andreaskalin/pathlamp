//! Guard beside `reload_lost_place.rs`: a place lost to one off the screen
//! is scrolled to (typed-place-after-resize, release 2).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use column_motions_common::*;
use mouse_select_common::{ok, selecting};
use reload_while_typing_common::reload;
use serde_json::json;
use typed_place_common::screen;

#[test]
fn a_line_replaced_that_starts_above_the_screen_is_scrolled_to() {
    let text = |line: &str| format!("first\n{line}\n{}", "short\n".repeat(30));
    let (mut view, _tmp) = selecting(&text(&"abc ".repeat(300)), "a.txt", 40, 16);
    column_on(&mut view);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 15 }),
    );
    place(&mut view, 2, 20 * 40 + 3);
    reload(&mut view, &text(&"XYZW".repeat(300)));
    let after = screen(&mut view);
    assert_eq!(
        (&after.at["line"], &after.at["col"]),
        (&json!(2), &json!(1))
    );
    let index = num(&after.at, "index") as u64;
    assert!((after.top..after.top + 14).contains(&index), "{after:?}");
}
