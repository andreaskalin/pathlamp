//! What changes while a search is held (keys-never-wait-for-a-search,
//! release 2; the last three rows of the table "While a search runs"): a
//! reload starts it again in the new text and a waiting Enter stays;
//! closing the document ends it, and the command that waits gets
//! `search.document_closed`; another command that moves the cursor wins,
//! and the command that waits gets 1005.

mod search_held_common;

use search_held_common::*;
use serde_json::json;

/// `TEXT` with the first `beta` below the cursor gone and two lines added
/// above: the answer of the old text is wrong in the new.
fn changed() -> String {
    format!("zzz 1\nzzz 2\n{}", TEXT.replace("a beta two", "a gone two"))
}

/// `/beta` accepted at line 2.
fn accepted(view: &mut Viewer) {
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.settle();
    assert_eq!(view.line(), 2, "the premise");
}

/// The prompt open with `beta` typed, the search held.
fn beta_held() -> Viewer {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.type_keys("beta");
    view.gate().wait_arrived(held + 1);
    view
}

#[test]
fn a_reload_starts_the_held_search_again_and_the_waiting_enter_stays() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("beta");
    twin.reload(&changed());
    twin.key("enter");
    let wanted = twin.seen();
    assert_eq!(twin.line(), 5, "the fixture: another match in the new text");

    let mut view = beta_held();
    view.key("enter");
    view.reload(&changed());
    assert_eq!(view.line(), 3, "read again, and Enter still waits");
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    view.release();
    assert_eq!(view.seen(), wanted);
    assert!(!view.prompt().starts_with('/'), "accepted");
}

#[test]
fn a_reload_while_n_waits_has_it_step_in_the_new_text() {
    let mut twin = Viewer::instant(TEXT);
    accepted(&mut twin);
    twin.reload(&changed());
    twin.keys(&["n", "j"]);
    let wanted = twin.seen();

    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    let held = view.gate().arrived();
    view.close();
    view.key("n");
    view.gate().wait_arrived(held + 1);
    view.key("j");
    view.reload(&changed());
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    view.release();
    assert_eq!(view.seen(), wanted);
}

#[test]
fn a_request_that_waits_when_the_document_is_closed_gets_document_closed() {
    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    let held = view.gate().arrived();
    view.close();
    let answer = view.request("search.next", json!({}));
    view.gate().wait_arrived(held + 1);
    assert!(answer.try_recv().is_err(), "not answered: it waits");

    let path = view.path.clone();
    view.run("doc.close", json!({ "path": path }));
    // At once, the search still held.
    let error = view.reply(&answer).unwrap_err();
    assert_eq!(error["data"]["kind"], "search.document_closed", "{error}");

    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    let list = view.run("doc.list", json!({}));
    assert!(!list.to_string().contains("doc.txt"), "{list}");
}

#[test]
fn closing_the_document_ends_the_search_that_enter_waits_for() {
    let mut view = beta_held();
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    let path = view.path.clone();
    view.run("doc.close", json!({ "path": path }));
    assert!(!view.shows("searching…"), "{:#?}", view.screen());

    view.release();
    let list = view.run("doc.list", json!({}));
    assert!(!list.to_string().contains("doc.txt"), "{list}");
    // The loop takes keys as before.
    view.key("esc");
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
}

#[test]
fn a_move_by_another_command_wins_and_the_waiting_request_is_1005() {
    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    let held = view.gate().arrived();
    view.close();
    let answer = view.request("search.next", json!({}));
    view.gate().wait_arrived(held + 1);
    assert!(answer.try_recv().is_err(), "not answered: it waits");

    let path = view.path.clone();
    view.run("nav.goto", json!({ "path": path, "line": 8 }));
    let error = view.reply(&answer).unwrap_err();
    assert_eq!(error["code"], 1005, "{error}");
    assert_eq!(view.line(), 8);

    view.release();
    assert_eq!(view.line(), 8, "the answer that comes later moves nothing");
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
}

#[test]
fn a_move_by_another_command_wins_over_a_waiting_n() {
    let mut view = Viewer::held(TEXT);
    accepted(&mut view);
    let held = view.gate().arrived();
    view.close();
    view.key("n");
    view.gate().wait_arrived(held + 1);
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    let path = view.path.clone();
    view.run("nav.goto", json!({ "path": path, "line": 8 }));
    assert_eq!(view.line(), 8);
    assert!(!view.shows("searching…"), "{:#?}", view.screen());

    view.release();
    assert_eq!(view.line(), 8);
}

#[test]
fn a_move_by_another_command_wins_over_a_waiting_enter() {
    let mut view = beta_held();
    view.key("enter");
    assert!(view.shows("searching…"), "{:#?}", view.screen());

    let path = view.path.clone();
    view.run("nav.goto", json!({ "path": path, "line": 8 }));
    assert_eq!(view.line(), 8);
    assert!(!view.shows("searching…"), "{:#?}", view.screen());

    view.release();
    assert_eq!(view.line(), 8);
}

#[test]
fn a_move_while_a_pattern_is_typed_is_not_undone_by_its_answer() {
    let mut view = beta_held();
    let path = view.path.clone();
    view.run("nav.goto", json!({ "path": path, "line": 8 }));
    assert_eq!(view.line(), 8);

    view.release();
    assert_eq!(view.line(), 8, "the move wins");
}
