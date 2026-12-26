//! What the reader, or a script, does in a list that is not complete
//! does not keep it from being filled in, as long as it stays the
//! document shown: the wheel, a click that follows nothing, a search. See
//! `list_fill_common`.

mod list_fill_common;

use list_fill_common::*;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_tui::Event;
use serde_json::{Value, json};

const REFERENCES: &str = "results:sym.references:helper";
const PARTIAL: [&str; 3] = [
    "main.rs:4:",
    "zz.rs:2:",
    "(indexing: there may be more references)",
];
const COMPLETE: [&str; 3] = ["main.rs:4:", "other.rs:2:", "zz.rs:2:"];

/// Asks for the references of `helper`, runs `meanwhile` in the partial
/// list, and waits for the index: the list is complete then.
#[track_caller]
fn filled_after(meanwhile: impl FnOnce(&mut Fixture)) -> Fixture {
    let mut f = two_open();
    f.command("sym.references name=helper");
    let shown = f.later("doc.text", json!({}));
    meanwhile(&mut f);
    f.until_indexed();
    assert_lines(&lines_of(&answered(&shown)), &PARTIAL);
    assert_eq!(f.current(), REFERENCES);
    assert_lines(&f.lines(), &COMPLETE);
    f
}

fn mouse(f: &Fixture, mouse: Mouse) {
    f.view.sender().send(Event::Mouse(mouse)).unwrap();
}

#[test]
fn a_wheel_tick_in_the_list_does_not_cancel() {
    let mut f = filled_after(|f| {
        mouse(
            f,
            Mouse::Wheel {
                down: true,
                col: 5,
                row: 3,
            },
        );
    });
    assert!(f.status().contains("indexed: 3 references"));
}

#[test]
fn a_click_that_follows_nothing_does_not_cancel() {
    // The row of the notice, below the breadcrumbs and two entries.
    let row = 4;
    let mut f = filled_after(|f| {
        mouse(
            f,
            Mouse::Click {
                button: MouseButton::Left,
                col: 3,
                row,
            },
        );
    });
    assert_eq!(f.here().1, 3, "the line clicked");
}

/// The matches highlighted, as the text of the line each is on.
fn matched(f: &mut Fixture) -> Vec<u64> {
    let found = ok(&mut f.view, "search.matches", json!({}));
    let matches = found["matches"].as_array().unwrap().iter();
    matches
        .map(|found| found["range"]["start"]["line"].as_u64().unwrap())
        .collect()
}

#[test]
fn a_search_in_the_list_goes_on_in_the_one_filled_in() {
    let mut f = filled_after(|f| {
        f.keys(&["/"]);
        f.typed("rs");
        f.keys(&["enter", "n"]);
    });
    assert!(f.cursor_text().starts_with("zz.rs:2:"), "the entry found");
    assert_eq!(matched(&mut f), [1, 2, 3]);
    f.keys(&["N"]);
    assert!(f.here().1 == 2, "the match before is the new entry's");
}

#[test]
fn a_script_that_moves_the_cursor_in_the_list_does_not_cancel() {
    let mut f = filled_after(|f| {
        f.later("view.cursor", json!({"line": 2}));
    });
    assert!(f.cursor_text().starts_with("zz.rs:2:"));
    f.keys(&["j"]);
    assert_eq!(f.here().1, 3);
}

/// The column cursor stays on its character of the entry; a selection
/// ends, for it is of other text now.
#[test]
fn the_cursor_mode_stays_on_its_character_and_a_selection_ends() {
    let mut selected = None;
    let mut f = filled_after(|f| {
        f.later("view.cursor", json!({"line": 2, "col": 4}));
        f.keys(&["v"]);
        selected = Some(f.later("sel.get", json!({})));
    });
    assert_eq!(answered(&selected.unwrap())["text"], "r");
    let at = ok(&mut f.view, "view.cursor", json!({}));
    assert_eq!((&at["line"], &at["col"]), (&json!(3), &json!(4)), "{at}");
    let selected = f.later("sel.get", json!({}));
    f.current();
    let none = selected.try_recv().unwrap().unwrap_err();
    assert_eq!(none.kind(), "sel.none");
}

/// Opens the prompt `opens` over the partial list, types `typed` and
/// waits for the index: the list is as it was. Then `closes`: it is
/// filled in.
#[track_caller]
fn filled_when_closed(opens: &str, typed: &str, closes: &str) -> Fixture {
    let mut f = two_open();
    f.command("sym.references name=helper");
    f.keys(&["j", opens]);
    f.typed(typed);
    f.until_indexed();
    assert_lines(&f.lines(), &PARTIAL);
    f.keys(&[closes]);
    assert_eq!(f.current(), REFERENCES);
    assert_lines(&f.lines(), &COMPLETE);
    f
}

#[test]
fn a_command_prompt_given_up_has_the_list_filled_in() {
    let mut f = filled_when_closed(":", "ab", "esc");
    assert!(f.cursor_text().starts_with("zz.rs:2:"));
    assert!(f.status().contains("indexed: 3 references"));
}

#[test]
fn a_command_run_in_the_list_has_it_filled_in() {
    let mut f = filled_when_closed(":", "view.scroll unit=line", "enter");
    assert_eq!(f.lines().len(), 3);
}

#[test]
fn a_search_given_up_has_the_list_filled_in() {
    let mut f = filled_when_closed("/", "main", "esc");
    assert!(f.cursor_text().starts_with("zz.rs:2:"));
}

#[test]
fn a_search_accepted_has_the_list_filled_in() {
    let mut f = filled_when_closed("/", "zz", "enter");
    assert!(f.cursor_text().starts_with("zz.rs:2:"));
    assert_eq!(matched(&mut f), [3]);
}

/// The command typed leaves the list: it is not filled in behind, and
/// going back to it does not do it either.
#[test]
fn a_prompt_that_leaves_the_list_cancels() {
    let mut f = two_open();
    f.command("sym.references name=helper");
    f.keys(&[":"]);
    f.typed("nav.back");
    f.until_indexed();
    f.keys(&["enter"]);
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
    ok(&mut f.view, "nav.forward", json!({}));
    assert_eq!(f.current(), REFERENCES);
    assert_lines(&f.lines(), &PARTIAL);
}

/// Of several lists asked for one after the other, the last is filled in.
#[test]
fn the_last_of_several_lists_is_filled_in() {
    let mut f = two_open();
    f.command("sym.definition name=main");
    f.command("sym.references name=helper");
    f.command("sym.references name=leaf");
    f.until_indexed();
    assert_eq!(f.current(), "results:sym.references:leaf");
    assert_lines(&f.lines(), &["other.rs:3:"]);
    ok(&mut f.view, "nav.back", json!({}));
    assert_lines(&f.lines(), &PARTIAL);
    let info: Value = ok(&mut f.view, "session.info", json!({}));
    assert_eq!(info["location"]["path"], REFERENCES);
}
