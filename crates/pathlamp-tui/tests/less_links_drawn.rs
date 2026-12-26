//! What there is to follow is what the reader sees (P121): a selected
//! link beside the screen is not followed by a key, and in a list one of
//! which nothing is on the screen is not followed at all.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

fn context(view: &mut EventLoop) -> String {
    ok(view, "pane.list", json!({}))["context"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A less viewer on a table whose only row is `cells`, laid out at its
/// full width and scrolled a column sideways, with rows below it to
/// scroll to. The first scroll from 0 lays the text out anew, which would
/// end a selection.
fn table(cells: &[&str]) -> (EventLoop, tempfile::TempDir) {
    let header = vec!["h"; cells.len()].join(" | ");
    let divider = vec!["---"; cells.len()].join("|");
    let row = cells.join(" | ");
    let below = "\n\np1\n\np2\n\np3\n\np4\n\np5\n";
    let (mut view, tmp) = less(&format!("| {header} |\n|{divider}|\n| {row} |{below}"));
    let wraps = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(wraps["kind"], "table", "premise");
    sideways(&mut view, 1);
    (view, tmp)
}

fn sideways(view: &mut EventLoop, offset: usize) {
    ok(view, "view.hscroll", json!({ "offset": offset }));
}

const WIDE: [&str; 5] = [
    "one",
    "[x](a.md)",
    "some words go here",
    "and some more words",
    "[y](b.md)",
];

// ----- a link beside the screen

#[test]
fn a_link_right_of_the_screen_is_not_followed_until_it_is_scrolled_to() {
    let (mut view, _tmp) = table(&WIDE);
    key(&mut view, "tab tab");
    assert!(!body(&mut view).contains('y'), "premise: right of it");
    goes_down(&mut view, "enter");
    sideways(&mut view, 30);
    assert!(body(&mut view).contains('y'), "premise: scrolled to");
    follows(&mut view, "enter", "b.md");
}

#[test]
fn a_link_left_of_the_screen_is_not_followed() {
    let (mut view, _tmp) = table(&WIDE);
    key(&mut view, "tab .");
    assert!(!body(&mut view).contains('x'), "premise: left of it");
    goes_down(&mut view, "enter");
}

#[test]
fn a_link_in_the_first_column_which_stays_is_followed_scrolled_sideways() {
    let mut cells = WIDE;
    cells[0] = "[z](c.md)";
    let (mut view, _tmp) = table(&cells);
    key(&mut view, "tab . .");
    assert!(body(&mut view).contains('z'), "premise: it stays");
    follows(&mut view, "enter", "c.md");
}

/// A link of one character of two columns, which is drawn whole or not at
/// all, moved a column at a time over the right edge, the edge of the
/// first column and, with one too wide to stay, the left edge.
#[test]
fn a_link_is_followed_exactly_where_its_character_is_drawn() {
    let words = "w".repeat(60);
    for first in ["1", "a first column of 34 columns wide."] {
        let cells = [first, &words[..30], "[漢](a.md)", &words];
        let (mut view, _tmp) = table(&cells);
        key(&mut view, "tab");
        let mut seen = [0, 0];
        for offset in 1..85 {
            sideways(&mut view, offset);
            let drawn = body(&mut view).contains('漢');
            seen[usize::from(drawn)] += 1;
            let wanted = if drawn { "link" } else { "document" };
            let at = body(&mut view);
            assert_eq!(context(&mut view), wanted, "{first}, {offset}:\n{at}");
        }
        assert!(seen.iter().all(|&n| n > 10), "premise: {seen:?}");
    }
}
