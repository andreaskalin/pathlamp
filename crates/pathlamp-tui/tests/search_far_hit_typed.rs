//! The search while it is typed scrolls sideways to its hit as well (release 5,
//! search-shows-a-far-hit, criterion 2), as `less` and vim (`incsearch`) do:
//! Escape gives back the view as it was before the prompt, sideways too, and
//! Enter keeps what is shown.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use serde_json::json;

const FAR: &str = HITS[0];
const NEARER: &str = HITS[1];

/// The documents, scrolled down a little and sideways to a place that shows no
/// hit, with the cursor mode off and on.
fn readers() -> impl Iterator<Item = (Reader, String)> {
    let open = |(doc, column): (Doc, bool)| {
        let what = format!("{}, column {column}", doc.name);
        let mut reader = doc.open();
        reader.ok("view.column", json!({ "enabled": column }));
        let down = json!({ "unit": "line", "count": 2 });
        reader.ok("view.scroll", down);
        reader.scroll_to(30);
        (reader, what)
    };
    let modes = |doc: Doc| [false, true].map(|column| (doc.clone(), column));
    documents().into_iter().flat_map(modes).map(open)
}

#[test]
fn the_search_shows_its_hit_while_it_is_typed() {
    for (mut reader, _) in readers() {
        reader.type_in("/", "HIT");
        reader.assert_shows(FAR, "three letters");
        reader.type_more("2");
        reader.assert_shows(NEARER, "one more");
    }
}

#[test]
fn escape_after_a_far_hit_gives_back_the_view_sideways_too() {
    for (mut reader, what) in readers() {
        let before = reader.shown();
        for typed in ["HIT1", "HIT2", "HIT3"] {
            reader.type_in("/", typed);
            let hit = format!("{typed}xyz");
            reader.assert_shows(&hit, "typed");
            reader.key("esc");
            assert_eq!(reader.shown(), before, "{what}: /{typed}");
        }
    }
}

/// A line without a hit shows the place that the search began at.
#[test]
fn a_line_typed_on_to_no_hit_gives_back_the_view_sideways_too() {
    for (mut reader, what) in readers() {
        let before = reader.shown();
        reader.type_in("/", "HIT1");
        reader.assert_shows(FAR, "typed");
        reader.type_more("q");
        assert_eq!(reader.shown().0, before.0, "{what}");
    }
}

#[test]
fn enter_keeps_what_the_typed_search_shows() {
    for (mut reader, what) in readers() {
        reader.type_in("/", "HIT2");
        reader.assert_shows(NEARER, "typed");
        let typed = (reader.sideways(), reader.body());
        reader.key("enter");
        assert_eq!((reader.sideways(), reader.body()), typed, "{what}");
    }
}

/// The first letters have their hit far to the right, and one more has it on
/// the screen that the prompt was opened on: so does typing it at once.
#[test]
fn each_typed_letter_starts_from_the_view_before_the_prompt() {
    let mut lines = vec!["abcdefghi ".repeat(30); 60];
    lines[5].replace_range(250..254, "HITx");
    lines[8].replace_range(110..114, "HITy");
    let doc = chopped(&(lines.join("\n") + "\n"));
    for column in [false, true] {
        let mut reader = doc.clone().open();
        reader.ok("view.column", json!({ "enabled": column }));
        reader.scroll_to(98);
        reader.type_in("/", "HIT");
        reader.assert_shows("HITx", "three letters");
        reader.type_more("y");
        reader.assert_shows("HITy", "one more");
        assert_eq!(reader.sideways(), 98, "column {column}");
        reader.key("backspace");
        reader.assert_shows("HITx", "one less");
    }
}
