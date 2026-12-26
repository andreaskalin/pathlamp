//! Corners of a results document that is not wrapped: the option, a
//! list made again or left and come back to, a resize, the cursor mode,
//! the empty entry's cell, very long entries.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;
mod results_unwrapped_common;

use pathlamp_tui::EventLoop;
use results_unwrapped_common::*;
use serde_json::json;

fn hscroll(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["hscroll"]
        .as_u64()
        .unwrap()
}

#[test]
fn the_option_does_not_wrap_a_list_that_was_cut_nor_cut_a_wrapped_one() {
    let (mut view, _dir) = listed();
    let wrapped = body(&mut view);
    for (enabled, rows) in [(false, shown(&entries(), 0)), (true, wrapped)] {
        ok(&mut view, "view.wrap", json!({ "enabled": enabled }));
        for value in [false, true] {
            ok(
                &mut view,
                "config.set",
                json!({ "name": "view.wrap", "value": value }),
            );
            assert_eq!(body(&mut view), rows, "{enabled}, the option {value}");
        }
    }
}

/// As in a text document that wraps, and in less.
#[test]
fn a_wrapped_list_scrolled_sideways_is_cut_and_wraps_again_at_0() {
    let (mut view, _dir) = listed();
    let wrapped = body(&mut view);
    go(&mut view, 4);
    scroll_to(&mut view, 20);
    assert_eq!(body(&mut view), shown(&entries(), 20));
    assert_eq!(cursor(&mut view), 4);
    scroll_to(&mut view, 0);
    assert_eq!(body(&mut view), wrapped);
    assert_eq!(cursor(&mut view), 4);
}

/// As a text document is.
#[test]
fn a_list_come_back_to_starts_wrapped_on_the_entry_that_was_followed() {
    let (mut view, _dir) = listed();
    let wrapped = body(&mut view);
    cut(&mut view);
    go(&mut view, 3);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), in_file(3));
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(at(&mut view), ("results".to_owned(), 3));
    assert_eq!(cursor(&mut view), 3);
    assert_eq!(body(&mut view), wrapped);
}

#[test]
fn a_list_left_scrolled_sideways_is_come_back_to_as_it_was() {
    let (mut view, _dir) = unwrapped(20);
    go(&mut view, 5);
    key(&mut view, "enter");
    assert_eq!(at(&mut view), in_file(6));
    ok(&mut view, "nav.back", json!({}));
    assert_eq!((cursor(&mut view), hscroll(&mut view)), (5, 20));
    assert_eq!(body(&mut view), shown(&entries(), 20));
    ok(&mut view, "nav.forward", json!({}));
    assert_eq!(at(&mut view), in_file(6));
}

#[test]
fn a_wider_view_scrolls_a_list_no_further_than_its_entries_reach() {
    let (mut view, _dir) = unwrapped(44);
    ok(
        &mut view,
        "view.resize",
        json!({ "width": 60, "height": HEIGHT }),
    );
    assert_eq!(hscroll(&mut view), 24, "84 columns less 60");
    let long = &entries()[2];
    assert_eq!(body(&mut view)[2], long[24..]);
}

#[test]
fn the_empty_entry_keeps_its_cell_when_other_rows_are_scrolled() {
    let (mut view, _dir) = unwrapped(20);
    go(&mut view, 1);
    step(&mut view, "next");
    step(&mut view, "next");
    assert_eq!(reversed_on(&mut view, row_of(2), WIDTH), [1]);
    ok(&mut view, "hints.show", json!({}));
    assert_eq!(body(&mut view)[1].chars().count(), 1, "its label");
    ok(&mut view, "hints.cancel", json!({}));
    click(&mut view, 1, row_of(2));
    assert_eq!(at(&mut view), in_file(2));
}

/// The column cursor goes along the one row to its end, no sideways
/// scroll with it, as in a text document, and the selection copies the
/// entry's text.
#[test]
fn the_cursor_mode_and_a_selection_reach_the_end_of_a_cut_entry() {
    let (mut view, _dir) = unwrapped(0);
    go(&mut view, 3);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "sel.start", json!({}));
    ok(&mut view, "view.goto", json!({ "target": "line_end" }));
    assert_eq!(cursor(&mut view), 3);
    assert_eq!(body(&mut view), shown(&entries(), 0));
    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    assert_eq!(copied().pop().unwrap(), entries()[2]);
}

/// Farther right than a screen can have columns, 65,535.
#[test]
fn a_very_long_entry_is_one_row_shown_to_its_end() {
    // `ö` and Cyrillic too: the columns are counted, not the bytes.
    for unit in ["0123456789", "ö12345678я", "日本語かな"] {
        let columns = if unit.starts_with('日') { 2 } else { 1 };
        let long = unit.repeat(10_000);
        let last = long.chars().count() * columns - usize::from(WIDTH);
        let text = format!("zz\n{long}\nzz\n");
        let (mut view, _dir) = filtered(&text, ".", WIDTH, HEIGHT);
        cut(&mut view);
        let tail = |from: usize| -> String {
            long.chars()
                .skip(from / columns)
                .take(usize::from(WIDTH) / columns)
                .collect()
        };
        for offset in [0, 70_000, last] {
            scroll_to(&mut view, offset);
            let rows = body(&mut view);
            assert_eq!(rows[..3], ["zz".to_owned(), tail(offset), "zz".to_owned()]);
        }
        let answer = ok(&mut view, "view.hscroll", json!({ "count": 1_000 }));
        assert_eq!(answer["offset"], last, "no further than its end");
    }
}

/// Searches the project of `dir` again and waits for the end.
fn search_again(view: &mut EventLoop, dir: &tempfile::TempDir, pattern: &str) {
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let bus = view.session_mut().registry().bus();
    let finished = bus.subscribe_in_process("search.finished");
    ok(
        view,
        "search.tree",
        json!({ "pattern": pattern, "path": root }),
    );
    while finished.try_recv().is_err() {
        view.turn().unwrap();
    }
    ok(view, "view.info", json!({}));
}

/// The list of a project search is one document, made again as it grows
/// and by the next search: cut while it is shown, as a text document is
/// over a reload.
#[test]
fn a_list_made_again_while_it_is_shown_stays_cut() {
    let (mut view, dir) = tree_listed();
    cut(&mut view);
    std::fs::write(dir.path().join("c.txt"), format!("zz {LONG}\n")).unwrap();
    search_again(&mut view, &dir, "zz");
    let mut rows = tree_entries();
    rows.extend(["c.txt".to_owned(), format!("  1: zz {LONG}")]);
    assert_eq!(body(&mut view), shown(&rows, 0));

    // Left for a match and searched from there, it is a new one.
    go(&mut view, 3);
    key(&mut view, "enter");
    search_again(&mut view, &dir, "zz");
    assert!(body(&mut view)[3].starts_with("foxtrot"));
}
