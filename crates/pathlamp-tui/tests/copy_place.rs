//! After a copy that ends the cursor mode the session is at the start of the
//! selection, as vim is after `y` (panes-keep-match, release 2), and the view
//! shows it. `copy_place_guards.rs` has what is so already.

mod copy_place_common;
mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;
mod resize_match_common;

use copy_place_common::*;
use mouse_select_common::*;
use prompt_keeps_column_common::{place, run};
use resize_match_common::{offset, search};
use serde_json::json;

/// `v` on `beta`, two words on.
#[test]
fn a_selection_made_forward_is_left_at_its_start() {
    for (name, copy) in COPIES {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        at(&mut view, WORDS, "beta");
        presses_of(&mut view, &["v", "w", "w"]);
        copy(&mut view);
        assert_eq!(copied(), ["beta gamma d"], "the fixture, {name}");
        assert_eq!(offset(&mut view), offset_of(WORDS, "beta"), "{name}");
    }
}

/// The place is known to the next command of the same request.
#[test]
fn the_next_command_of_the_request_finds_the_start_of_the_selection() {
    let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
    at(&mut view, WORDS, "beta");
    presses_of(&mut view, &["v", "w", "w"]);
    let commands = [
        ("sel.yank", json!({ "target": "selection" })),
        ("session.info", json!({})),
    ];
    let answers = run(&mut view, &commands, true);
    assert_eq!(
        answers[1]["location"]["pos"]["offset"],
        offset_of(WORDS, "beta")
    );
}

/// The selection starts on another line than it ends on.
#[test]
fn a_selection_of_several_lines_is_left_on_its_first() {
    for (name, copy) in COPIES {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        at(&mut view, WORDS, "beta");
        presses_of(&mut view, &["v", "j", "j"]);
        copy(&mut view);
        assert_eq!(offset(&mut view), offset_of(WORDS, "beta"), "{name}");
        assert_eq!(cursor(&mut view), 1, "the view, {name}");
    }
}

/// `V` selects whole rows, from the first character of the first.
#[test]
fn a_selection_of_rows_made_downward_is_left_at_its_start() {
    for (name, copy) in COPIES {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        at(&mut view, WORDS, "beta");
        presses_of(&mut view, &["V", "j"]);
        copy(&mut view);
        assert_eq!(copied(), ["alpha beta gamma delta\none two three\n"]);
        assert_eq!(offset(&mut view), 0, "{name}");
        assert_eq!(cursor(&mut view), 1, "the view, {name}");
    }
}

/// The rows of one line that wraps: the view is on the first of them, where
/// the cursor mode begins again.
#[test]
fn a_selection_over_the_rows_of_one_line_is_left_on_its_first_row() {
    let text = format!("{}\nend\n", "some words that wrap ".repeat(8));
    let (mut view, _dir) = selecting(&text, "a.txt", 40, 12);
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 6 }));
    presses_of(&mut view, &["v", "j", "j", "y"]);
    assert_eq!(offset(&mut view), 5);
    key(&mut view, "v");
    assert_eq!(offset(&mut view), 0, "the first row's first character");
}

/// The start has been scrolled off: the view goes back to show it, as vim
/// does.
#[test]
fn a_selection_that_starts_above_the_screen_is_shown_from_its_start() {
    let text = many_lines();
    for (name, copy) in COPIES {
        let (mut view, _dir) = selecting(&text, "a.txt", 60, 12);
        ok(&mut view, "view.cursor", json!({ "line": 20, "col": 6 }));
        key(&mut view, "v");
        presses(&mut view, "j", 30);
        let wanted = json!({ "line": 20, "col": 6, "offset": offset_of(&text, "row 20") + 5 });
        assert!(
            top(&mut view) >= 20,
            "the fixture: line 20 is off the screen"
        );
        copy(&mut view);
        assert_eq!(place(&mut view), wanted, "{name}");
        assert_eq!(cursor(&mut view), 20, "the view, {name}");
        let shown = screen(&mut view);
        assert!(
            shown.iter().any(|row| row.contains("row 20 ")),
            "{name}: {shown:#?}"
        );
    }
}

/// A drag in the cursor mode selects and leaves the column cursor where it
/// was; the copy ends the mode.
#[test]
fn a_selection_made_with_the_mouse_in_the_mode_is_left_at_its_start() {
    for copies in [false, true] {
        let (mut view, _dir) = selecting(WORDS, "a.txt", 60, 12);
        copy_on_select(&mut view, copies);
        at(&mut view, WORDS, "last");
        let from = cell_of(&mut view, "two three", 0);
        let to = cell_of(&mut view, "two three", 4);
        drag(&mut view, from, to);
        if !copies {
            key(&mut view, "y");
        }
        assert_eq!(copied(), ["two t"], "the fixture, copy_on_select {copies}");
        assert_eq!(
            offset(&mut view),
            offset_of(WORDS, "two three"),
            "copy_on_select {copies}"
        );
        assert_eq!(cursor(&mut view), 2, "the view, copy_on_select {copies}");
    }
}

/// `n` finds the first match after the start, not after the end, and `N` the
/// one before the start.
#[test]
fn a_search_goes_on_from_the_start_of_the_selection() {
    let text = "a zz b zz c zz d zz e zz f\n";
    let matches: Vec<usize> = text.match_indices("zz").map(|(at, _)| at).collect();
    for (name, wanted) in [("n", matches[2]), ("N", matches[0])] {
        let (mut view, _dir) = selecting(text, "a.txt", 60, 12);
        search(&mut view, "zz");
        presses_of(&mut view, &["n", "v", "v", "w", "w", "w", "w", "y"]);
        key(&mut view, name);
        assert_eq!(offset(&mut view), wanted, "{name}");
    }
}

/// `g d` reads the name the selection starts on.
#[test]
fn go_to_definition_reads_the_name_the_selection_starts_on() {
    let text = "fn alpha() {}\nfn beta() {}\nfn main() { alpha(); beta(); }\n";
    let (mut view, _dir) = selecting(text, "a.rs", 60, 12);
    ok(&mut view, "view.cursor", json!({ "line": 3, "col": 13 }));
    presses_of(&mut view, &["v", "f", "b", "y"]);
    // Found or not (the project is not indexed), the answer has the name.
    let name = match dispatch(&mut view, "sym.definition", json!({})) {
        Ok(found) => found["name"].clone(),
        Err(error) => error["data"]["name"].clone(),
    };
    assert_eq!(name, "alpha");
}
