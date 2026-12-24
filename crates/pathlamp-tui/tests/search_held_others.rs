//! What another client does to the view and the prompt while a key's command
//! waits for the search worker (keys-never-wait-for-a-search, release 2;
//! points 3 and 5 of its review): a move of the view wins as a jump does, and
//! an Enter that waits belongs to its prompt.

mod search_held_common;

use search_held_common::*;
use serde_json::{Value, json};

/// `/beta` accepted at line 2, then `n` and `j` held.
fn n_waits() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.keys(&["n", "j"]);
    view.gate().wait_arrived(held + 1);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view
}

/// `/beta` typed and Enter, held.
fn enter_waits() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.settle();
    view.close();
    view.type_keys("beta");
    view.keys(&["enter", "j"]);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view
}

/// `method` wins over the `n` that waits: the cursor is on `line` for good.
fn wins_over_n(method: &str, params: Value, line: u64) {
    let mut view = n_waits();
    view.run(method, params);
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.line(), line);
    view.release();
    assert_eq!(view.line(), line, "neither `n` nor `j` ran");
}

#[test]
fn view_goto_wins_over_a_waiting_n() {
    wins_over_n("view.goto", json!({ "target": "line", "value": 7 }), 7);
}

#[test]
fn view_cursor_wins_over_a_waiting_n() {
    wins_over_n("view.cursor", json!({ "line": 6 }), 6);
}

#[test]
fn keys_fed_by_another_client_win_over_a_waiting_n() {
    wins_over_n("keys.feed", json!({ "keys": "j j j" }), 5);
}

#[test]
fn a_move_of_the_view_wins_over_a_waiting_enter() {
    let mut view = enter_waits();
    view.run("view.goto", json!({ "target": "line", "value": 7 }));
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
    view.release();
    assert_eq!(view.line(), 7);
}

#[test]
fn a_move_of_the_view_wins_while_the_view_waits_for_a_reload() {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("beta");
    view.settle();
    view.close();
    view.reload(&format!("zz\n{TEXT}"));
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.run("view.goto", json!({ "target": "line", "value": 7 }));
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
}

/// What only looks, and what does not move the cursor, leaves the keys.
#[test]
fn a_command_that_moves_nothing_leaves_what_waits() {
    let mut view = n_waits();
    view.run("session.info", json!({}));
    view.run("view.redraw", json!({}));
    view.run("view.goto", json!({ "target": "line", "value": 2 }));
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    assert_eq!(view.line(), 4);
}
