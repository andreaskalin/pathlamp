//! The less profile's keys for links and lists (P121), by keys on the
//! virtual client: `enter` follows where there is something to follow
//! and is a line down elsewhere; `tab` and `shift-tab` select a link.

mod less_links_common;
mod list_fill_common;
mod no_watch;

use less_links_common::*;
use serde_json::json;

// ----- lists of results

#[test]
fn enter_opens_the_entry_at_the_cursor_in_a_list_of_matching_lines() {
    for (keys, line) in [("enter", 1), ("j enter", 3), ("j j enter", 5)] {
        let (mut view, _tmp) = filtered("less");
        follows(&mut view, keys, "lines.txt");
        assert_eq!(at(&mut view).1, line, "{keys}");
    }
}

#[test]
fn j_and_e_scroll_to_the_entry_that_enter_opens() {
    let (mut view, _tmp) = filtered("less");
    assert_eq!(key(&mut view, "e"), [LINE_DOWN]);
    assert_eq!(at(&mut view), ("results".to_owned(), 2));
    assert_eq!(key(&mut view, "j"), [LINE_DOWN]);
    assert_eq!(at(&mut view), ("results".to_owned(), 3));
    assert_eq!(key(&mut view, "k"), ["view.scroll count=-1 unit=line"]);
    follows(&mut view, "enter", "lines.txt");
    assert_eq!(at(&mut view).1, 3);
}

/// In the file opened there is nothing to follow; back in the list the
/// same entry opens again.
#[test]
fn after_an_entry_enter_is_a_line_down_and_back_in_the_list_it_opens_again() {
    let (mut view, _tmp) = filtered("less");
    follows(&mut view, "j enter", "lines.txt");
    goes_down(&mut view, "enter");
    assert_eq!(at(&mut view).1, 4);
    assert_eq!(key(&mut view, "left"), ["nav.back"]);
    assert_eq!(current(&mut view), "results");
    follows(&mut view, "enter", "lines.txt");
    assert_eq!(at(&mut view).1, 3);
}

/// `view.follow` takes no count: a typed one is dropped.
#[test]
fn a_count_before_enter_on_an_entry_opens_the_entry() {
    let (mut view, _tmp) = filtered("less");
    key(&mut view, "j");
    follows(&mut view, "2 enter", "lines.txt");
    assert_eq!(at(&mut view).1, 3);
}

#[test]
fn enter_opens_the_entry_of_a_project_search() {
    // Line 1 names the file, the two below are its matches.
    for (keys, line) in [("enter", 1), ("j enter", 1), ("j j enter", 2)] {
        let (mut view, _tmp) = searched("less");
        follows(&mut view, keys, "m.rs");
        assert_eq!(at(&mut view).1, line, "{keys}");
    }
}

/// The complete list of references to `helper`: asked once to have the
/// project indexed, and again.
fn references() -> list_fill_common::Fixture {
    use list_fill_common::{assert_lines, fixture, list, ok};
    let mut fixture = fixture();
    ok(&mut fixture.view, "view.column", json!({"enabled": false}));
    ok(&mut fixture.view, "keys.profile", json!({"name": "less"}));
    let ask = json!({"name": "helper"});
    ok(&mut fixture.view, "sym.references", ask.clone());
    fixture.until_indexed();
    ok(&mut fixture.view, "nav.back", json!({}));
    ok(&mut fixture.view, "sym.references", ask);
    assert_eq!(fixture.current(), list("references", "helper"), "premise");
    assert_lines(&fixture.lines(), &["main.rs:4:", "other.rs:2:"]);
    fixture
}

#[test]
fn enter_opens_the_entry_of_a_list_of_references() {
    for (keys, place) in [("enter", ("main.rs", 4)), ("j enter", ("other.rs", 2))] {
        let mut fixture = references();
        let ran = key(&mut fixture.view, keys);
        assert_eq!(
            ran.last().map(String::as_str),
            Some(FOLLOW),
            "`{keys}` ran {ran:?}"
        );
        assert_eq!(fixture.here(), (place.0.to_owned(), place.1), "{keys}");
    }
}

// ----- a directory

#[test]
fn enter_opens_the_entry_at_the_cursor_in_a_directory() {
    let (mut view, _tmp) = listing("less");
    follows(&mut view, "j enter", "n.md");
    goes_down(&mut view, "enter");
    let (mut view, _tmp) = listing("less");
    assert_eq!(key(&mut view, "enter"), [FOLLOW]);
    assert_eq!(current(&mut view), "sub");
    follows(&mut view, "enter", "inner.md");
}
