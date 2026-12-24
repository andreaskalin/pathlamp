//! A resize that moves nothing, then a reload, does not scroll a search
//! being typed (typed-place-after-resize, release 2).
//!
//! Each case types a search, makes the screen another size in a way that
//! leaves the row numbers of the top and of the cursor, and reloads a
//! text with one line in capitals: a line between where the search began
//! and the match, neither the cursor's nor the match's.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod reload_while_typing_common;
mod typed_place_common;

use column_motions_common::*;
use mouse_common::{file, key};
use mouse_select_common::{ok, selecting_path};
use proptest::prelude::*;
use reload_while_typing_common::{reload, type_keys};
use serde_json::json;
use typed_place_common::*;

#[test]
fn a_taller_screen_then_a_reload_keeps_the_screen() {
    let from = From::Cursor(6, 7, 0);
    stays((40, 8), from, "short 20", &[(40, 38)], 14);
}

#[test]
fn a_lower_screen_then_a_reload_keeps_the_screen() {
    let from = From::Cursor(2, 9, 0);
    stays((40, 24), from, "short 59", &[(40, 21)], 22);
}

#[test]
fn a_lower_screen_then_a_reload_keeps_the_screen_with_the_mode_off() {
    stays((40, 12), From::Scrolled(5), "short 59", &[(40, 10)], 19);
}

/// The story's screen and search: 80x24, the cursor at 45:75 scrolled
/// three rows up, `gamma d`. Line 43 is changed.
#[test]
fn the_storys_screen_made_lower_then_a_reload_keeps_the_screen() {
    let from = From::Cursor(45, 75, -3);
    stays((80, 24), from, "gamma d", &[(80, 20)], 43);
}

#[test]
fn the_storys_screen_made_lower_and_back_then_a_reload_keeps_the_screen() {
    let from = From::Cursor(45, 75, -3);
    stays((80, 24), from, "gamma d", &[(80, 12), (80, 24)], 43);
}

/// Line 1 is the JSON; the reload puts an empty line above it, so it is
/// line 2. The view and the session are at one place after Escape, as
/// they were before the prompt.
#[test]
fn escape_after_a_reload_of_one_line_json_leaves_view_and_session_at_one_place() {
    let records: Vec<String> = (1..=60)
        .map(|n| format!("{{\"id\":{n},\"text\":\"{}\"}}", "some words ".repeat(6)))
        .collect();
    let json = format!("[{}]\n", records.join(","));
    let first = json.replace("\"id\":3,", "\"id\":333333,");
    let (_tmp, path) = file("a.json", &first);
    let mut view = selecting_path(&path, 30, 8);
    column_on(&mut view);
    place(&mut view, 1, 1547);
    key(&mut view, "/");
    type_keys(&mut view, "zzz");
    reload(&mut view, &first);
    reload(&mut view, &format!("\n{json}"));
    key(&mut view, "esc");
    let at = report(&mut view);
    let session = ok(&mut view, "session.info", json!({}))["location"]["pos"].clone();
    assert_eq!(at["line"], json!(2), "the fixture: the JSON's line: {at}");
    assert_eq!(
        (&at["line"], &at["col"]),
        (&session["line"], &session["col"]),
        "the view {at} and the session {session}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever the new height, a reload that changes a line between the
    /// start of the search and its match keeps the screen.
    #[test]
    fn a_resize_then_a_reload_keeps_the_screen(
        cursor_mode: bool,
        start in 1usize..=20,
        far in 8usize..=25,
        between in 1usize..=24,
        height in prop_oneof![5u16..8, 9u16..=45],
        back: bool,
    ) {
        // A `short N` line with two digits, so its name is its own.
        let target = (start + far).max(11);
        let target = if target % 3 == 0 || target % 15 == 10 { target + 1 } else { target };
        let target = if target % 3 == 0 || target % 15 == 10 { target + 1 } else { target };
        let line = start + 1 + between % (target - start - 1);
        let pattern = format!("short {target}");
        let from = if cursor_mode {
            From::Cursor(start, 1, 0)
        } else {
            From::Scrolled(i64::try_from(start).unwrap())
        };
        prop_assume!(changed(line) != text());
        let (mut view, _tmp) = typing((40, 8), from, &pattern);
        resize(&mut view, (40, height));
        if back {
            resize(&mut view, (40, 8));
        }
        let before = screen(&mut view);
        prop_assume!(before.rows.iter().any(|row| row.contains(&pattern)));
        prop_assume!(before.at["line"] != json!(line));
        reload(&mut view, &changed(line));
        prop_assert_eq!(screen(&mut view), before);
        key(&mut view, "esc");
        let (view_at, session_at) = places(&mut view);
        prop_assert_eq!(view_at, session_at);
    }
}
