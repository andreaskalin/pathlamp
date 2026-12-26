//! Search in a results document that is not wrapped, with a match right
//! of the screen: as in a text document that is not wrapped. The text
//! document here has the lines of the list, all of which the filter
//! takes, so the two are compared step by step.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;
mod results_unwrapped_common;

use pathlamp_tui::EventLoop;
use results_unwrapped_common::*;
use serde_json::{Value, json};

/// Matches of `needle` on line 1 and, right of the screen, on line 3.
fn lines() -> Vec<String> {
    vec![
        "needle zz".to_owned(),
        "zz one".to_owned(),
        format!("zz {} needle", "a".repeat(100)),
        "zz two".to_owned(),
    ]
}

/// What is seen of a search: the rows, which of their cells are drawn
/// reversed, the sideways scroll and the cursor.
#[derive(Debug, PartialEq)]
struct Seen {
    rows: Vec<String>,
    reversed: Vec<Vec<u16>>,
    hscroll: Value,
    line: u64,
    index: Value,
}

fn seen(view: &mut EventLoop) -> Seen {
    let rows = body(view);
    let reversed = (2..HEIGHT)
        .map(|row| reversed_on(view, row, WIDTH))
        .collect();
    Seen {
        rows,
        reversed,
        hscroll: ok(view, "view.info", json!({}))["hscroll"].clone(),
        line: cursor(view),
        index: ok(view, "view.cursor", json!({}))["index"].clone(),
    }
}

/// Searches, steps and scrolls; what is seen after each.
fn searched(view: &mut EventLoop) -> Vec<(&'static str, Seen)> {
    let mut all = Vec::new();
    key(view, "/");
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": "needle" }),
    );
    key(view, "enter");
    all.push(("searched", seen(view)));
    ok(view, "search.next", json!({}));
    all.push(("next", seen(view)));
    scroll_to(view, 70);
    all.push(("scrolled to the match", seen(view)));
    ok(view, "search.prev", json!({}));
    all.push(("prev, scrolled", seen(view)));
    scroll_to(view, 0);
    ok(view, "search.next", json!({}));
    all.push(("next, unscrolled", seen(view)));
    all
}

fn unwrapped_list() -> (EventLoop, tempfile::TempDir) {
    let (mut view, dir) = filtered(&(lines().join("\n") + "\n"), "zz", WIDTH, HEIGHT);
    cut(&mut view);
    assert_eq!(body(&mut view), shown(&lines(), 0), "the premise");
    (view, dir)
}

#[test]
fn a_search_goes_as_in_an_unwrapped_text_document() {
    let (mut text, _dir) = selecting(&(lines().join("\n") + "\n"), "a.txt", WIDTH, HEIGHT);
    cut(&mut text);
    let (mut list, _list_dir) = unwrapped_list();
    for ((step, expected), (_, got)) in searched(&mut text).into_iter().zip(searched(&mut list)) {
        assert_eq!(got, expected, "{step}");
    }
}

#[test]
fn the_match_right_of_the_screen_is_marked_when_scrolled_to() {
    let (mut view, _dir) = unwrapped_list();
    key(&mut view, "/");
    ok(
        &mut view,
        "prompt.edit",
        json!({ "action": "insert", "text": "needle" }),
    );
    key(&mut view, "enter");
    ok(&mut view, "search.next", json!({}));
    assert_eq!(cursor(&mut view), 3);
    scroll_to(&mut view, 70);
    // The match starts in column 105 of the line.
    assert_eq!(body(&mut view)[2], format!("{} needle", "a".repeat(33)));
    assert_eq!(
        reversed_on(&mut view, row_of(3), WIDTH),
        [35, 36, 37, 38, 39, 40]
    );
}
