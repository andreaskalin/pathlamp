//! What `tab` and a sideways scroll do with links as before
//! (tab-selects-what-is-seen, release 5).

mod less_links_common;
mod no_watch;
mod tab_to_seen_common;

use less_links_common::{follows, key, ok};
use serde_json::json;
use tab_to_seen_common::Cell::{Link, Text};
use tab_to_seen_common::*;

/// A link of which a part is on the screen, on either side, is selected
/// where it is.
#[test]
fn a_link_with_a_cell_on_the_screen_is_selected_without_a_scroll() {
    let text = table_text(&[vec![Text(30), Link(10), Text(30), Text(40)]]);
    let (mut view, _tmp) = unwrapped(&text);
    let widest = sideways(&mut view, 1000);
    let mut seen = 0;
    for offset in 0..=widest {
        let (mut view, _tmp) = unwrapped(&text);
        sideways(&mut view, offset);
        if !on_screen(&mut view, 0) {
            continue;
        }
        seen += 1;
        next(&mut view);
        assert_eq!(hscroll(&mut view), offset);
        assert_eq!(selected(&mut view).1, [url(0)], "offset {offset}");
    }
    assert!(seen > 20 && seen < widest, "premise: {seen} of {widest}");
}

/// The first column stays in place: its link is selected where it is, at
/// every offset, and back from a link that was scrolled to.
#[test]
fn a_link_in_the_first_column_is_selected_without_a_scroll() {
    let text = table_text(&[vec![Link(4), Text(30), Link(5), Text(20)]]);
    let (mut view, _tmp) = unwrapped(&text);
    let widest = sideways(&mut view, 1000);
    for offset in 0..=widest {
        let (mut view, _tmp) = unwrapped(&text);
        sideways(&mut view, offset);
        next(&mut view);
        assert_eq!(hscroll(&mut view), offset);
        drawn_selected(&mut view, 0, &format!("offset {offset}"));
    }
    sideways(&mut view, 20);
    next(&mut view);
    next(&mut view);
    assert!(on_screen(&mut view, 1), "premise");
    let at = hscroll(&mut view);
    prev(&mut view);
    assert_eq!(hscroll(&mut view), at);
    drawn_selected(&mut view, 0, "back");
}

/// Links that are all on the screen: in the order of the rows, without a
/// scroll, and the selection stays at either end.
#[test]
fn links_on_the_screen_are_gone_through_in_order_and_stop_at_the_ends() {
    let text = table_text(&[vec![Link(4), Link(4)], vec![Link(4), Text(4)]]);
    let (mut view, _tmp) = unwrapped(&text);
    for n in [0, 1, 2, 2] {
        next(&mut view);
        drawn_selected(&mut view, n, "next");
        assert_eq!(hscroll(&mut view), 0);
    }
    for n in [1, 0, 0] {
        prev(&mut view);
        drawn_selected(&mut view, n, "prev");
        assert_eq!(hscroll(&mut view), 0);
    }
}

/// The reader's own sideways scroll keeps the selection of a table's
/// link, also where it takes the link off the screen.
#[test]
fn a_sideways_scroll_of_a_table_keeps_the_selection() {
    let text = table_text(&[vec![Text(3), Link(4), Text(60)]]);
    let (mut view, _tmp) = unwrapped(&text);
    next(&mut view);
    sideways(&mut view, 1);
    drawn_selected(&mut view, 0, "scrolled a column");
    sideways(&mut view, 40);
    assert_eq!(selected(&mut view).0, "", "off the screen");
    sideways(&mut view, 0);
    drawn_selected(&mut view, 0, "back");
}

/// A wrapped list is laid out anew when the reader scrolls it sideways,
/// which ends the selection.
#[test]
fn a_sideways_scroll_of_a_wrapped_list_ends_the_selection() {
    let (mut view, _tmp) = results();
    next(&mut view);
    assert!(selected(&mut view).0.starts_with("x Alpha"), "premise");
    sideways(&mut view, 30);
    assert_eq!(selected(&mut view).0, "");
}

/// An entry of which a part is on the screen is selected where it is.
#[test]
fn an_entry_of_a_list_with_a_cell_on_the_screen_is_selected_without_a_scroll() {
    let (mut view, _tmp) = results();
    sideways(&mut view, 100);
    next(&mut view);
    assert_eq!(hscroll(&mut view), 100);
    assert!(selected(&mut view).0.starts_with("www"), "premise");
}

/// A link that the table's own scroll brought to the screen is followed.
#[test]
fn enter_follows_a_link_the_reader_scrolled_to() {
    let text = "| h | h | h |\n|---|---|---|\n| [a](a.md) | wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww | [b](b.md) |\n";
    let (mut view, _tmp) = unwrapped(text);
    ok(&mut view, "view.hscroll", json!({ "offset": 1000 }));
    key(&mut view, "tab tab");
    follows(&mut view, "enter", "b.md");
}
