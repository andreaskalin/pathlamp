//! While a search runs, each key is answered at once
//! (keys-never-wait-for-a-search, release 2; the table "While a search
//! runs" of the design): a typed character is drawn, Escape and Ctrl-C
//! end the search, and Enter and `n` wait for the answer, the keys after
//! them behind them in their order. What the reader ends up with is what
//! an instant search gives.

mod search_held_common;

use search_held_common::*;

/// The prompt open with `al` typed and answered, then held.
fn al_typed_then_held() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("al");
    view.settle();
    view.close();
    view
}

#[test]
fn a_character_is_drawn_at_once_and_the_old_marks_stay_until_the_answer() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("al");
    let old = twin.seen();
    twin.type_keys("p");
    let wanted = twin.seen();
    assert_ne!(old.cells, wanted.cells, "the fixture: the marks differ");

    let mut view = al_typed_then_held();
    assert_eq!(view.seen(), old, "the premise");
    let held = view.gate().arrived();
    let redraws = view.redraws();
    view.key("p");
    view.gate().wait_arrived(held + 1);
    assert!(view.prompt().starts_with("/alp"), "{:?}", view.prompt());
    assert!(view.redraws() > redraws, "the key is drawn");
    let meanwhile = view.seen();
    assert_eq!((meanwhile.cells, meanwhile.at), (old.cells, old.at));

    view.release();
    assert_eq!(view.seen(), wanted);
    assert!(view.prompt().starts_with("/alp"));
}

/// `key` typed while the search of `/alp` is held: it ends at once, where
/// it began, and the answer that comes later changes nothing.
fn ends_at_once(key: &str) {
    let mut twin = Viewer::instant(TEXT);
    let began = twin.seen();
    twin.key("/");
    twin.type_keys("alp");
    assert_ne!(twin.seen().cells, began.cells, "the fixture");

    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.type_keys("alp");
    view.gate().wait_arrived(held + 1);
    view.key(key);
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
    assert_eq!(view.seen(), began, "at once, the search still held");

    view.release();
    assert_eq!(view.seen(), began, "and after the worker is done");
}

#[test]
fn escape_ends_a_held_search_at_once() {
    ends_at_once("esc");
}

#[test]
fn ctrl_c_ends_a_held_search_at_once() {
    ends_at_once("ctrl-c");
}

/// `key` typed while an Enter and the keys after it wait: they are
/// dropped, and the view is where the search began.
fn drops_the_keys_that_wait(key: &str) {
    let mut view = Viewer::held(TEXT);
    let began = view.seen();
    view.key("/");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.type_keys("beta");
    view.gate().wait_arrived(held + 1);
    view.keys(&["enter", "n", "j", "j"]);
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    view.key(key);
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.seen(), began, "at once, the search still held");

    view.release();
    assert_eq!(view.seen(), began, "none of the keys that waited ran");
    // And the loop takes keys as before.
    view.key("j");
    assert_eq!(view.line(), 2);
}

#[test]
fn escape_drops_the_keys_that_wait_behind_enter() {
    drops_the_keys_that_wait("esc");
}

#[test]
fn ctrl_c_drops_the_keys_that_wait_behind_enter() {
    drops_the_keys_that_wait("ctrl-c");
}

/// `/beta` accepted at line 2, instantly or not.
fn accepted(view: &mut Viewer) {
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 2, "the premise");
}

/// `key` while `n` waits: it ends, the cursor stays, and the keys behind
/// `n` are dropped.
fn ends_a_waiting_n(key: &str) {
    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    let history = view.history();
    let held = view.gate().arrived();
    view.close();
    view.key("n");
    view.gate().wait_arrived(held + 1);
    view.keys(&["j", "j"]);
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    view.key(key);
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.line(), 2);

    view.release();
    assert_eq!(view.line(), 2, "neither `n` nor the keys behind it ran");
    assert_eq!(view.history(), history);
}

#[test]
fn escape_ends_a_waiting_n_and_drops_what_is_behind_it() {
    ends_a_waiting_n("esc");
}

#[test]
fn ctrl_c_ends_a_waiting_n_and_drops_what_is_behind_it() {
    ends_a_waiting_n("ctrl-c");
}

#[test]
fn enter_and_the_keys_after_it_wait_and_run_in_their_order() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("beta");
    twin.keys(&["enter", "n", "j"]);
    let wanted = twin.seen();
    assert_eq!(twin.line(), 4, "the fixture: `n` to line 3, then down");
    let mut other = Viewer::instant(TEXT);
    other.key("/");
    other.type_keys("beta");
    other.keys(&["enter", "j", "n"]);
    assert_eq!(other.line(), 3, "the fixture: the order matters");

    let mut view = Viewer::held(TEXT);
    let began = view.seen();
    view.key("/");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.type_keys("beta");
    view.gate().wait_arrived(held + 1);
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.keys(&["n", "j"]);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.at(), began.at, "nothing has moved");
    assert_eq!(view.history(), began.history, "nothing is accepted");

    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.seen(), wanted);
}

#[test]
fn n_shows_searching_and_ends_as_an_instant_search_would() {
    let mut twin = Viewer::instant(TEXT);
    accepted(&mut twin);
    let before = twin.seen();
    twin.keys(&["n", "j"]);
    let wanted = twin.seen();

    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    assert_eq!(view.seen(), before, "the premise");
    let held = view.gate().arrived();
    view.close();
    view.key("n");
    view.gate().wait_arrived(held + 1);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.key("j");
    assert_eq!(view.at(), before.at, "`j` waits behind `n`");

    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.seen(), wanted);
}
