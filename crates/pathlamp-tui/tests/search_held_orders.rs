//! Orders of keys and reloads over a held search that end as an instant
//! search does (keys-never-wait-for-a-search, release 2): what the
//! implementer found beside the acceptance tests.

mod search_held_common;

use std::time::Instant;

use pathlamp_tui::Event;
use search_held_common::*;
use serde_json::json;

/// `TEXT` with `lines` lines more above it, the newest next to it: the
/// view then goes back to where the search began by itself.
fn lower(lines: usize) -> String {
    let above: String = (1..=lines).map(|n| format!("zz {n}\n")).collect();
    above + TEXT
}

/// `/al` accepted where the cursor stands, on line 1.
fn accepted_in_place(view: &mut Viewer) {
    view.key("/");
    view.type_keys("al");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 1, "the premise");
}

/// `/beta` accepted at line 2.
fn accepted(view: &mut Viewer) {
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 2, "the premise");
}

#[test]
fn a_character_typed_between_two_reloads_moves_to_its_match() {
    let steps = |view: &mut Viewer| {
        view.key("?");
        view.reload(&lower(1));
        view.key("b");
        view.reload(&lower(2));
    };
    let mut twin = Viewer::instant(TEXT);
    accepted_in_place(&mut twin);
    steps(&mut twin);
    let mut view = Viewer::held(TEXT);
    accepted_in_place(&mut view);
    view.close();
    steps(&mut view);
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

#[test]
fn enter_on_an_empty_line_waits_over_a_reload() {
    let open = |view: &mut Viewer| {
        accepted_in_place(view);
        view.key("/");
        view.reload(&lower(1));
        view.key("/");
        view.key("backspace");
    };
    let mut twin = Viewer::instant(TEXT);
    open(&mut twin);
    twin.reload(&lower(2));
    twin.key("enter");
    assert_eq!(twin.line(), 5, "the fixture: the second match");

    let mut view = Viewer::held(TEXT);
    open(&mut view);
    view.settle();
    view.close();
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.reload(&lower(2));
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

#[test]
fn an_invalid_pattern_leaves_the_match_of_the_valid_one_not_answered_yet() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("alpi(");
    assert_eq!(twin.at()["line"], 3, "the fixture: that of `alpi`");

    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.close();
    view.type_keys("alpi(");
    view.key("enter");
    view.release();
    twin.key("enter");
    assert_eq!((view.seen(), view.status()), (twin.seen(), twin.status()));
    assert!(view.prompt().starts_with("/alpi("), "{:?}", view.prompt());
}

#[test]
fn a_step_back_and_a_command_of_the_command_prompt_wait_too() {
    let keys = ["N", "k", ":"];
    let mut twin = Viewer::instant(TEXT);
    accepted(&mut twin);
    twin.keys(&keys);
    twin.type_keys("search.next");
    twin.key("enter");

    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    view.close();
    view.keys(&keys);
    view.type_keys("search.next");
    view.key("enter");
    assert_eq!(view.line(), 2, "all of it waits behind `N`");
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

/// `n` waits for an `x`, so the key after it resolves to `n` and itself.
#[test]
fn a_key_that_resolves_to_two_steps_runs_both_and_what_is_behind() {
    let bind = |view: &mut Viewer| {
        accepted(view);
        for (keys, command) in [("n x", "view.redraw"), ("Q", "search.next count=2")] {
            let params = json!({ "keys": keys, "command": command, "context": "document" });
            view.run("keys.bind", params);
        }
    };
    let mut twin = Viewer::instant(TEXT);
    bind(&mut twin);
    twin.keys(&["n", "Q", "j", "j"]);
    assert_eq!(twin.line(), 8, "the fixture: to 3, to 6, and two down");

    let mut view = Viewer::held(TEXT);
    bind(&mut view);
    // Each search takes longer than a turn waits, also once released.
    let gate = view.gate().hook();
    view.view.session_mut().hold_search(move || {
        gate();
        std::thread::sleep(3 * WAIT);
    });
    view.close();
    view.keys(&["n", "Q", "j", "j"]);
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

#[test]
fn a_paste_waits_behind_enter() {
    let mut twin = Viewer::instant(TEXT);
    let paste = |view: &mut Viewer| {
        view.key("enter");
        view.key("/");
        view.send(Event::Paste("again".into()));
    };
    twin.key("/");
    twin.type_keys("beta");
    paste(&mut twin);

    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.close();
    view.type_keys("beta");
    paste(&mut view);
    assert!(view.prompt().starts_with("/beta"), "{:?}", view.prompt());
    view.release();
    assert_eq!((view.seen(), view.status()), (twin.seen(), twin.status()));
}

#[test]
fn closing_another_document_leaves_the_search_that_is_typed() {
    let other = |view: &mut Viewer| {
        let path = view.path.replace("doc.txt", "other.txt");
        std::fs::write(&path, "other\n").unwrap();
        std::fs::canonicalize(path).unwrap()
    };
    let open = |view: &mut Viewer, path: &std::path::Path| {
        let first = view.path.clone();
        view.run("doc.open", json!({ "path": path }));
        view.run("doc.open", json!({ "path": first }));
        view.key("/");
    };
    let mut twin = Viewer::instant(TEXT);
    let path = other(&mut twin);
    open(&mut twin, &path);
    twin.type_keys("beta");
    twin.run("doc.close", json!({ "path": path }));

    let mut view = Viewer::held(TEXT);
    let path = other(&mut view);
    open(&mut view, &path);
    view.close();
    view.type_keys("beta");
    view.run("doc.close", json!({ "path": path }));
    view.release();
    assert_eq!(view.at(), twin.at());
    assert_eq!(view.cells(), twin.cells());
}

#[test]
fn closing_the_session_does_not_wait_for_a_stuck_worker() {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.close();
    view.type_keys("beta");
    view.gate().wait_arrived(1);
    let started = Instant::now();
    view.run("session.close", json!({}));
    // The gate is still closed.
    let Viewer { hold, view, .. } = view;
    drop(view);
    assert!(started.elapsed() < DEADLINE);
    hold.0.check();
}
