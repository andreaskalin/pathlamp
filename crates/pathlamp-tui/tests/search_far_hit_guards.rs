//! Guard (release 5, search-shows-a-far-hit): what is so already and stays so
//! when a search scrolls sideways to its hit.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use serde_json::json;

/// Wrapped lines show every hit, and are not scrolled to one.
#[test]
fn guard_wrapped_lines_are_not_scrolled_sideways() {
    let wrapping = |doc: Doc| Doc { wraps: None, ..doc };
    for doc in [wrapping(chopped(&long_lines())), wrapping(code())] {
        for column in [false, true] {
            let mut reader = doc.clone().open();
            reader.ok("view.column", json!({ "enabled": column }));
            let before = reader.shown();
            reader.type_in("/", PATTERN);
            assert_eq!(reader.sideways(), 0, "typed");
            reader.key("esc");
            assert_eq!(reader.shown(), before);
            reader.search(PATTERN);
            for hit in [HITS[0], HITS[1], HITS[2], HITS[0]] {
                assert_eq!(reader.sideways(), 0, "{hit}");
                assert_eq!(Some(reader.at()), reader.doc.text.find(hit));
                reader.key("n");
            }
        }
    }
}

/// In the cursor mode the view keeps its sideways scroll already.
#[test]
fn guard_a_hit_on_the_screen_moves_nothing_with_the_cursor_mode_on() {
    let mut cells = cells();
    cells[8][120] = "HIT4xyz".to_owned();
    for doc in [csv("wide.csv", &cells), table("wide.md", &cells)] {
        let mut reader = doc.open();
        reader.ok("view.column", json!({ "enabled": true }));
        reader.scroll_to(1190);
        reader.search("HIT4xyz");
        reader.assert_shows("HIT4xyz", "search.start");
        reader.key("n");
        reader.type_in("/", "HIT2");
        reader.assert_shows(HITS[1], "typed");
        assert_eq!(reader.sideways(), 1190);
        reader.key("enter");
        reader.assert_shows(HITS[1], "entered");
        assert_eq!(reader.sideways(), 1190);
    }
}

/// From a view scrolled sideways, whatever is typed on the way.
#[test]
fn guard_escape_gives_back_the_view_sideways_too() {
    for doc in documents() {
        for column in [false, true] {
            let mut reader = doc.clone().open();
            reader.ok("view.column", json!({ "enabled": column }));
            reader.scroll_to(60);
            let before = reader.shown();
            for typed in ["HIT1", "HIT3", "HIT1q", "q"] {
                reader.key("/");
                for letter in typed.chars() {
                    reader.type_more(&letter.to_string());
                }
                reader.key("esc");
                assert_eq!(reader.shown(), before, "{}: /{typed}", reader.doc.name);
            }
        }
    }
}

/// The place that an accepted search left has its sideways scroll.
#[test]
fn guard_the_way_back_from_a_search_has_the_view_it_began_at() {
    for doc in documents() {
        let mut reader = doc.open();
        reader.scroll_to(60);
        let before = reader.shown();
        reader.type_in("/", "HIT1");
        reader.key("enter");
        reader.ok("nav.back", json!({}));
        assert_eq!(reader.shown(), before, "{}", reader.doc.name);
    }
}

/// A first column that leaves the others too few columns moves with them, so a
/// hit in it may be off the screen.
#[test]
fn guard_a_hit_in_a_first_column_that_moves_is_brought_into_view() {
    let mut cells = cells();
    for row in &mut cells {
        row[0] = format!("{}{}", row[0], "=".repeat(30));
    }
    cells[10][0] = format!("HIT0xyz{}", "=".repeat(30));
    let mut reader = Doc {
        frozen: 0,
        ..csv("wide.csv", &cells)
    }
    .open();
    reader.scroll_to(300);
    reader.search("HIT0xyz");
    reader.assert_shows("HIT0xyz", "from 300");
}

/// Only a search and a jump from a results list do.
#[test]
fn guard_a_plain_goto_with_a_column_does_not_scroll_sideways() {
    for doc in documents() {
        let mut reader = doc.open();
        let path = reader.ok("doc.info", json!({}))["path"].clone();
        let offset = reader.doc.text.find(HITS[0]).unwrap();
        let before = &reader.doc.text[..offset];
        let line = before.matches('\n').count() + 1;
        let col = offset - before.rfind('\n').unwrap();
        for to in [
            json!({ "path": path, "line": line, "col": col }),
            json!({ "path": path, "offset": offset }),
        ] {
            reader.go_to(1);
            reader.ok("nav.goto", to);
            assert_eq!((reader.at(), reader.sideways()), (offset, 0));
        }
    }
}
