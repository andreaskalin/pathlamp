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

// ----- links of a document

#[test]
fn tab_selects_a_link_and_enter_follows_it() {
    for (keys, name) in [
        ("tab enter", "a.md"),
        ("tab tab enter", "b.md"),
        ("tab tab tab enter", "c.md"),
    ] {
        let (mut view, _tmp) = less(THREE);
        follows(&mut view, keys, name);
    }
}

#[test]
fn shift_tab_selects_backwards() {
    for (keys, name) in [
        ("shift-tab enter", "c.md"),
        ("tab tab shift-tab enter", "a.md"),
    ] {
        let (mut view, _tmp) = less(THREE);
        follows(&mut view, keys, name);
    }
}

/// Scrolled by the wheel, which leaves the choice.
#[test]
fn a_link_still_on_the_screen_after_a_scroll_is_followed() {
    let (mut view, _tmp) = less(THREE);
    assert_eq!(
        key(&mut view, "tab tab"),
        ["view.goto direction=next target=link"; 2]
    );
    wheel_to_top(&mut view, 1);
    assert!(
        body(&mut view).contains('b'),
        "premise: still on the screen"
    );
    follows(&mut view, "enter", "b.md");
}

#[test]
fn a_scroll_by_a_key_ends_the_choice_of_a_link_still_on_the_screen() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab tab j");
    assert!(
        body(&mut view).contains('b'),
        "premise: still on the screen"
    );
    goes_down(&mut view, "enter");
}

/// Off the screen there is nothing to follow; the wheel brings it back.
#[test]
fn with_the_link_scrolled_off_by_the_wheel_it_is_followed_when_back() {
    let (mut view, _tmp) = less(AT_THE_TOP);
    key(&mut view, "tab");
    wheel_to_top(&mut view, 6);
    assert!(!body(&mut view).contains('a'), "premise: off the screen");
    assert_eq!(ok(&mut view, "pane.list", json!({}))["context"], "document");
    wheel_to_top(&mut view, 0);
    assert!(body(&mut view).contains('a'), "premise: back");
    follows(&mut view, "enter", "a.md");
}

/// The same with all the keys of one request, between which nothing but
/// the view moves.
#[test]
fn the_keys_of_one_request_see_the_choice_end() {
    let (mut view, _tmp) = less(AT_THE_TOP);
    assert_eq!(
        key(&mut view, "tab space enter home enter"),
        [
            "view.goto direction=next target=link",
            "view.scroll unit=page",
            LINE_DOWN,
            "view.goto target=top",
            LINE_DOWN,
        ]
    );
    assert_eq!(current(&mut view), "start.md");
}

/// The link's row is the one just above the screen.
#[test]
fn a_link_one_row_above_the_screen_is_not_followed() {
    let (mut view, _tmp) = less(AT_THE_TOP);
    key(&mut view, "tab");
    wheel_to_top(&mut view, 1);
    assert_eq!(ok(&mut view, "pane.list", json!({}))["context"], "document");
    wheel_to_top(&mut view, 0);
    follows(&mut view, "enter", "a.md");
}

/// The link's row is the one just below the screen.
#[test]
fn a_link_one_row_below_the_screen_is_not_followed_until_it_is_back() {
    let (mut view, _tmp) = less("p1\n\np2\n\np3\n\np4\n\n[a](a.md)\n\np5\n\np6\n");
    scroll_to_top(&mut view, 3);
    key(&mut view, "tab");
    wheel_to_top(&mut view, 2);
    assert!(
        !body(&mut view).contains('a'),
        "premise: below, its row is 8"
    );
    assert_eq!(ok(&mut view, "pane.list", json!({}))["context"], "document");
    wheel_to_top(&mut view, 3);
    assert!(body(&mut view).contains('a'), "premise: back");
    follows(&mut view, "enter", "a.md");
}

/// A link of three rows at width 40.
const WRAPPED: &str = "[first one two three four five six seven eight nine ten \
    eleven twelve thirteen fourteen fifteen sixteen seventeen last](a.md)";

#[test]
fn a_wrapped_link_of_which_the_last_rows_are_on_the_screen_is_followed() {
    let (mut view, _tmp) = less(&format!("{WRAPPED}\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n"));
    key(&mut view, "tab");
    wheel_to_top(&mut view, 1);
    let shown = body(&mut view);
    assert!(
        !shown.contains("first") && shown.contains("last"),
        "{shown}"
    );
    follows(&mut view, "enter", "a.md");
}

#[test]
fn a_wrapped_link_of_which_the_first_row_is_on_the_screen_is_followed() {
    let (mut view, _tmp) = less(&format!("p1\n\np2\n\n{WRAPPED}\n\np3\n\np4\n\np5\n"));
    let shown = body(&mut view);
    assert!(
        shown.contains("first") && !shown.contains("last"),
        "{shown}"
    );
    key(&mut view, "tab");
    let shown = body(&mut view);
    assert!(
        shown.contains("first") && !shown.contains("last"),
        "{shown}"
    );
    follows(&mut view, "enter", "a.md");
}

#[test]
fn a_count_before_enter_with_a_link_selected_follows_it() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab");
    follows(&mut view, "2 enter", "a.md");
}

#[test]
fn after_following_and_going_back_enter_is_a_line_down_until_a_link_is_selected() {
    let (mut view, _tmp) = less(THREE);
    follows(&mut view, "tab enter", "a.md");
    goes_down(&mut view, "enter");
    assert_eq!(key(&mut view, "left"), ["nav.back"]);
    assert_eq!(current(&mut view), "start.md");
    goes_down(&mut view, "enter");
    key(&mut view, "home");
    follows(&mut view, "tab enter", "a.md");
}

/// The events of a terminal, one turn each.
#[test]
fn a_terminals_tab_and_enter_select_and_follow() {
    let (mut view, _tmp) = less(THREE);
    for notation in ["tab", "enter"] {
        view.sender()
            .send(pathlamp_tui::Event::Key(
                pathlamp_keymap::parse(notation).unwrap(),
            ))
            .unwrap();
        view.turn().unwrap();
    }
    assert_eq!(current(&mut view), "a.md");
}

// ----- where `enter` is another context's, and the link's again after

#[test]
fn the_cursor_mode_keeps_enter_and_the_link_is_followed_after_it() {
    let (mut view, _tmp) = less(THREE);
    // Entered by the command: `esc v` would end the choice.
    key(&mut view, "tab");
    ok(&mut view, "view.column", json!({"enabled": true}));
    let ran = key(&mut view, "enter");
    assert!(ran[0].starts_with("sel.yank target=selection"), "{ran:?}");
    assert_eq!(current(&mut view), "start.md");
    key(&mut view, "q");
    follows(&mut view, "enter", "a.md");
}

#[test]
fn a_selection_made_and_ended_by_command_leaves_the_choice() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab");
    select_text(&mut view, 7);
    ok(&mut view, "sel.clear", json!({}));
    follows(&mut view, "enter", "a.md");
}

/// The line down moves on.
#[test]
fn the_line_down_of_enter_with_a_selection_ends_the_choice() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab");
    select_text(&mut view, 7);
    goes_down(&mut view, "enter");
    ok(&mut view, "sel.clear", json!({}));
    goes_down(&mut view, "enter");
}

#[test]
fn a_focused_pane_keeps_enter_and_the_link_is_followed_after_it() {
    let (mut view, _tmp) = less(&format!("# T\n\n{THREE}"));
    ok(
        &mut view,
        "pane.open",
        json!({"name": "toc", "focus": false}),
    );
    key(&mut view, "tab");
    ok(&mut view, "pane.focus", json!({"name": "toc"}));
    assert_eq!(key(&mut view, "enter"), ["pane.focus name=document"]);
    follows(&mut view, "enter", "a.md");
}

#[test]
fn open_hints_take_no_enter_and_the_link_is_followed_after_them() {
    let (mut view, _tmp) = less(THREE);
    key(&mut view, "tab");
    ok(&mut view, "hints.show", json!({}));
    assert_eq!(key(&mut view, "enter"), Vec::<String>::new());
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(key(&mut view, "esc"), ["hints.cancel"]);
    follows(&mut view, "enter", "a.md");
}

#[test]
fn an_open_prompt_keeps_enter_and_the_link_is_followed_after_it() {
    let (mut view, _tmp) = less(THREE);
    assert_eq!(
        key(&mut view, "tab : enter"),
        [
            "view.goto direction=next target=link",
            "prompt.open kind=command",
            "prompt.accept",
        ]
    );
    assert_eq!(current(&mut view), "start.md");
    follows(&mut view, "enter", "a.md");
}

// ----- the user's `[keys.link]`

#[test]
fn a_users_link_binding_is_in_effect_only_with_something_to_follow() {
    let (mut view, _tmp) = configured(THREE, "vi", "[keys.link]\n\"@\" = \"view.follow\"\n");
    assert_eq!(key(&mut view, "@"), Vec::<String>::new());
    follows(&mut view, "tab @", "a.md");
}

#[test]
fn a_users_link_binding_wins_over_the_less_profiles() {
    let (mut view, _tmp) = configured(
        THREE,
        "less",
        "[keys.link]\nenter = \"view.scroll unit=half_page\"\n",
    );
    assert_eq!(key(&mut view, "enter"), [LINE_DOWN]);
    assert_eq!(
        key(&mut view, "tab enter"),
        [
            "view.goto direction=next target=link",
            "view.scroll unit=half_page",
        ]
    );
}
