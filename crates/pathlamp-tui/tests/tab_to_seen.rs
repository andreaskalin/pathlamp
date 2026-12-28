//! `tab` selects a link that the reader sees (tab-selects-what-is-seen,
//! release 5): when the link it selects has no cell on the screen, the
//! view scrolls sideways until its first cell is seen, and the link stays
//! selected.

mod less_links_common;
mod no_watch;
mod tab_to_seen_common;

use less_links_common::{at, body, follows, key, ok, opened};
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::json;
use tab_to_seen_common::Cell::{Link, Text};
use tab_to_seen_common::*;

/// Four links, on two rows, of a table of more than 100 columns.
fn wide() -> String {
    table_text(&[
        vec![Link(4), Text(30), Link(5), Text(30), Link(6)],
        vec![Text(2), Link(4), Text(2), Text(2), Text(2)],
    ])
}

#[test]
fn tab_selects_each_link_of_a_wide_table_and_shows_it() {
    let (mut view, _tmp) = unwrapped(&wide());
    for n in [0, 1, 2, 3, 3] {
        next(&mut view);
        drawn_selected(&mut view, n, &format!("tab to {n}"));
    }
}

#[test]
fn shift_tab_selects_each_link_of_a_wide_table_and_shows_it() {
    let (mut view, _tmp) = unwrapped(&wide());
    for n in [3, 2, 1, 0, 0] {
        prev(&mut view);
        drawn_selected(&mut view, n, &format!("shift-tab to {n}"));
    }
}

/// At an end `tab` selects the same link again: one that the reader has
/// scrolled away from is shown.
#[test]
fn tab_at_an_end_shows_the_link_that_was_scrolled_away() {
    let text = table_text(&[vec![Text(3), Link(4), Text(60), Link(4), Text(30)]]);
    let (mut view, _tmp) = unwrapped(&text);
    next(&mut view);
    next(&mut view);
    sideways(&mut view, 0);
    assert!(!on_screen(&mut view, 1), "premise");
    next(&mut view);
    drawn_selected(&mut view, 1, "the last");
    prev(&mut view);
    sideways(&mut view, 1000);
    assert!(!on_screen(&mut view, 0), "premise");
    prev(&mut view);
    drawn_selected(&mut view, 0, "the first");
}

/// Wherever the reader has scrolled to, a link that is off the screen,
/// on either side, is shown from its first cell.
#[test]
fn a_link_beside_the_screen_is_shown_from_every_offset() {
    let text = table_text(&[vec![Text(30), Text(30), Link(10), Text(30), Text(30)]]);
    let (mut view, _tmp) = unwrapped(&text);
    let widest = sideways(&mut view, 1000);
    let mut beside = 0;
    for offset in 0..=widest {
        let (mut view, _tmp) = unwrapped(&text);
        sideways(&mut view, offset);
        if on_screen(&mut view, 0) {
            continue;
        }
        beside += 1;
        next(&mut view);
        drawn_selected(&mut view, 0, &format!("offset {offset}"));
    }
    assert!(beside > 20, "premise: {beside} of {widest}");
}

/// A character of two columns is drawn whole or not at all: a half at
/// the edge is no cell.
#[test]
fn a_wide_character_cut_at_an_edge_is_scrolled_to() {
    let words = "w".repeat(40);
    let text =
        format!("| h | h | h |\n|---|---|---|\n| {words} | [漢](https://e.test/0) | {words} |\n");
    let (mut view, _tmp) = unwrapped(&text);
    let widest = sideways(&mut view, 1000);
    for offset in 0..=widest {
        let (mut view, _tmp) = unwrapped(&text);
        sideways(&mut view, offset);
        next(&mut view);
        let (shown, links) = selected(&mut view);
        assert_eq!(links, [url(0)], "offset {offset}");
        assert!(shown.starts_with('漢'), "offset {offset}: {shown:?}");
    }
}

/// From a link far to the right back to one in the column that stays: it
/// is on the screen, so nothing moves.
#[test]
fn a_link_in_the_first_column_is_gone_back_to_without_a_scroll() {
    let text = table_text(&[vec![Link(4), Text(40), Link(5)]]);
    let (mut view, _tmp) = unwrapped(&text);
    next(&mut view);
    assert_eq!(hscroll(&mut view), 0, "as before");
    next(&mut view);
    drawn_selected(&mut view, 1, "right");
    let at = hscroll(&mut view);
    assert!(at > 0, "premise");
    prev(&mut view);
    drawn_selected(&mut view, 0, "back");
    assert_eq!(hscroll(&mut view), at);
}

/// With the column cursor on, which has a place of its own to show.
#[test]
fn tab_shows_the_link_with_the_column_cursor_on() {
    let (mut view, _tmp) = unwrapped(&wide());
    ok(&mut view, "view.column", json!({ "enabled": true }));
    for n in [0, 1, 2, 3] {
        next(&mut view);
        let (shown, links) = selected(&mut view);
        assert!(links.contains(&url(n)), "tab to {n}: {links:?} {shown:?}");
        assert!(shown.contains(first(n)), "tab to {n}: {shown:?}");
    }
}

/// The key, in each profile that has it, and Enter on what is seen.
#[test]
fn the_tab_key_shows_what_enter_follows() {
    let words = "w".repeat(60);
    let text = format!("| h | h | h |\n|---|---|---|\n| [a](a.md) | {words} | [b](b.md) |\n");
    for profile in ["less", "vi", "emacs"] {
        let (mut view, _tmp) = opened("start.md", &text, profile);
        ok(&mut view, "view.wrap", json!({ "enabled": false }));
        key(&mut view, "tab tab");
        assert_eq!(selected(&mut view).0, "b", "{profile}");
        follows(&mut view, "enter", "b.md");
    }
}

/// Scrolls the list to where `x Bravo` is left of the screen and selects
/// it, the second entry.
fn to_bravo(view: &mut EventLoop) {
    assert_eq!(sideways(view, 100), 100);
    assert!(!body(view).contains('v'), "premise: left of the screen");
    next(view);
    next(view);
}

/// A list that wraps, scrolled sideways, has its lines chopped. The scroll
/// back to the entry wraps them again, and it stays selected.
#[test]
fn an_entry_left_of_a_scrolled_list_is_selected_and_shown() {
    let (mut view, _tmp) = results();
    to_bravo(&mut view);
    let shown = selected(&mut view).0;
    assert!(shown.starts_with("x Bravo"), "{shown:?}");
    follows(&mut view, "enter", "lines.txt");
    assert_eq!(at(&mut view).1, 2);
}

#[test]
fn an_entry_left_of_a_list_that_is_not_wrapped_is_selected_and_shown() {
    let (mut view, _tmp) = results();
    let wraps = ok(&mut view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(wraps["enabled"], false, "premise");
    to_bravo(&mut view);
    let shown = selected(&mut view).0;
    assert!(shown.starts_with("x Bravo"), "{shown:?}");
    follows(&mut view, "enter", "lines.txt");
    assert_eq!(at(&mut view).1, 2);
}

/// The scroll that `tab` made keeps the selection; the reader's next one
/// ends it as before.
#[test]
fn a_scroll_after_the_one_that_tab_made_ends_the_selection() {
    let (mut view, _tmp) = results();
    to_bravo(&mut view);
    assert!(selected(&mut view).0.starts_with("x Bravo"), "selected");
    sideways(&mut view, 30);
    assert_eq!(selected(&mut view).0, "");
}

/// A table of one to three rows and two to five columns, with a link
/// among its cells.
fn table() -> impl Strategy<Value = Vec<Vec<tab_to_seen_common::Cell>>> {
    let cell = prop_oneof![(1usize..12).prop_map(Link), (1usize..45).prop_map(Text),];
    (2usize..6, 1usize..4)
        .prop_flat_map(move |(columns, rows)| {
            prop::collection::vec(prop::collection::vec(cell.clone(), columns), rows)
        })
        .prop_filter("a link", |rows| {
            rows.iter().flatten().any(|cell| matches!(cell, Link(_)))
        })
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::with_cases(48)
    })]

    /// `tab` to the last link and `shift-tab` to the first: each is drawn
    /// as selected when it is, one that was on the screen is selected
    /// without a scroll, and the view never moves up or down.
    #[test]
    fn every_link_of_a_table_is_shown_when_it_is_selected(
        rows in table(),
        offset in 0u64..150,
    ) {
        let links = rows.iter().flatten().filter(|cell| matches!(cell, Link(_))).count();
        let (mut view, _tmp) = unwrapped(&table_text(&rows));
        sideways(&mut view, offset);
        let top = info(&mut view)["top"].clone();
        let forth = (0..links).map(|n| (true, n));
        let back = (0..links - 1).rev().map(|n| (false, n));
        for (forward, n) in forth.chain(back) {
            let (seen, was) = (on_screen(&mut view, n), hscroll(&mut view));
            if forward {
                next(&mut view);
            } else {
                prev(&mut view);
            }
            let (shown, selected) = selected(&mut view);
            prop_assert_eq!(selected, vec![url(n)], "link {}: {:?}", n, shown);
            prop_assert!(shown.contains(first(n)) || seen, "link {}: {:?}", n, shown);
            if seen {
                prop_assert_eq!(hscroll(&mut view), was, "link {} was seen", n);
            }
            prop_assert_eq!(info(&mut view)["top"].clone(), top.clone());
        }
    }
}
