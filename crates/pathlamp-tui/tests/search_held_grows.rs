//! A document that keeps growing while a search is held
//! (keys-never-wait-for-a-search, release 2; point 1 of its review): text
//! added at the end lets the search that runs go on, and its answer is that
//! of the moment the key was pressed. No search is started again for it, so
//! one that takes longer than the time between two lines still ends.

mod search_held_common;

use search_held_common::*;
use serde_json::json;

/// `TEXT` and what a program has written after it.
fn grown(lines: usize) -> String {
    let more: String = (1..=lines).map(|n| format!("more {n}\n")).collect();
    format!("{TEXT}{more}")
}

/// `/pattern` accepted.
fn accepted(view: &mut Viewer, pattern: &str) {
    view.key("/");
    view.type_keys(pattern);
    view.key("enter");
    view.settle();
}

/// `text` as it grows to `grown(4)`, while the search is held after
/// `pressed`, of which `searches` begin one; nothing is looked for anew.
/// They are fewer than the workers there may be.
fn grows_while_held(view: &mut Viewer, pressed: &[&str], searches: usize) {
    let held = view.gate().arrived();
    view.close();
    view.keys(pressed);
    view.gate().wait_arrived(held + searches);
    let asked = view.gate().arrived();
    for lines in 1..=4 {
        view.reload(&grown(lines));
        assert!(view.shows("searching…"), "{:#?}", view.screen());
    }
    assert_eq!(view.gate().arrived(), asked, "the search began anew");
    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
}

/// The held viewer ends as one that had the keys before the text grew,
/// but for the marks, which are those of the new text.
fn ends_as_before(accepted_pattern: &str, pressed: &[&str], line: u64) {
    let mut twin = Viewer::instant(TEXT);
    accepted(&mut twin, accepted_pattern);
    twin.keys(pressed);
    twin.reload(&grown(4));
    assert_eq!(twin.line(), line, "the fixture");

    let mut view = Viewer::held(TEXT);
    accepted(&mut view, accepted_pattern);
    grows_while_held(&mut view, pressed, 1);
    assert_eq!(view.at(), twin.at());
    assert_eq!(view.history(), twin.history());
    assert_eq!(view.seen().rows, twin.seen().rows);
}

#[test]
fn n_steps_and_the_keys_behind_it_run() {
    ends_as_before("beta", &["n", "j"], 4);
}

#[test]
fn a_waiting_v_begins_on_its_match() {
    let mut view = Viewer::held(TEXT);
    view.run("view.column", json!({ "enabled": false }));
    accepted(&mut view, "beta");
    view.keys(&["j", "j", "j"]);
    grows_while_held(&mut view, &["v"], 1);
    assert_eq!((view.line(), &view.at()["col"]), (5, &json!(9)));
}

#[test]
fn enter_accepts_the_match_and_the_marks_are_those_of_the_new_text() {
    let mut view = Viewer::held(TEXT);
    view.key("/");
    grows_while_held(&mut view, &["b", "e", "enter", "n"], 2);
    assert_eq!(view.line(), 3);
    let marks = view.cells();
    let mut fresh = Viewer::instant(&grown(4));
    accepted(&mut fresh, "be");
    fresh.key("n");
    assert_eq!(marks, fresh.cells(), "right after the end");
}

/// The text added has a match, but Enter was pressed before.
#[test]
fn no_match_is_an_answer_too() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("mo");
    twin.key("enter");
    let refused = twin.status();
    assert!(refused.trim_start().starts_with("/mo"), "{refused:?}");

    let mut view = Viewer::held(TEXT);
    view.key("/");
    grows_while_held(&mut view, &["m", "o", "enter"], 2);
    assert_eq!(view.status(), refused);
    assert_eq!(view.line(), 1);
    assert!(view.shows("no current match"), "{:#?}", view.screen());
}

#[test]
fn a_match_in_the_last_line_while_that_line_grows() {
    let last = |end: &str| format!("{TEXT}the qu{end}");
    let mut view = Viewer::held(&last(""));
    let held = view.gate().arrived();
    view.key("/");
    view.close();
    view.type_keys("u$");
    view.key("enter");
    view.gate().wait_arrived(held + 2);
    let asked = view.gate().arrived();
    for end in ["t", "ta", "ta and", "ta and more\nnew"] {
        view.reload(&last(end));
    }
    assert_eq!(view.gate().arrived(), asked, "the search began anew");
    view.release();
    assert!(!view.prompt().starts_with('/'), "{:?}", view.prompt());
    assert_eq!((view.line(), &view.at()["col"]), (9, &json!(6)));
}

/// The cursor stands in the line that grows.
#[test]
fn n_from_the_line_that_grows() {
    let last = |end: &str| format!("{TEXT}the beta{end}");
    let mut view = Viewer::held(&last(""));
    accepted(&mut view, "beta");
    view.key("N");
    view.settle();
    assert_eq!(view.line(), 9, "the fixture");
    let held = view.gate().arrived();
    view.close();
    view.key("n");
    view.gate().wait_arrived(held + 1);
    let asked = view.gate().arrived();
    for end in [" x", " x and", " x and beta\nbeta"] {
        view.reload(&last(end));
    }
    assert_eq!(view.gate().arrived(), asked, "the search began anew");
    view.release();
    assert_eq!(view.line(), 2, "round the end there was");
}

/// A pattern applied before the document grew is looked for in the new text
/// once, however often that grows meanwhile, and the view follows.
#[test]
fn a_line_being_typed_goes_on_over_every_reload() {
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("beta");
    twin.reload(&grown(4));

    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.type_keys("beta");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.reload(&grown(1));
    view.gate().wait_arrived(held + 1);
    let asked = view.gate().arrived();
    view.reload(&grown(2));
    view.reload(&grown(4));
    assert_eq!(view.gate().arrived(), asked, "the search began anew");
    view.release();
    assert_eq!(view.seen(), twin.seen());
    assert_eq!(view.status(), twin.status());
}

#[test]
fn a_followed_file_that_grows() {
    let mut view = Viewer::held(TEXT);
    accepted(&mut view, "beta");
    view.run("user.follow", json!({ "state": "start" }));
    grows_while_held(&mut view, &["n", "j"], 1);
    assert_eq!(view.line(), 4);
}

/// Text that changes, also at its end, is searched anew.
#[test]
fn a_change_starts_the_search_again() {
    for new in [
        format!("zz\n{TEXT}"),
        TEXT.replace("last line\n", "last word\nmore\n"),
        TEXT.replace("last line\n", ""),
    ] {
        let mut view = Viewer::held(TEXT);
        accepted(&mut view, "beta");
        let held = view.gate().arrived();
        view.close();
        view.key("n");
        view.gate().wait_arrived(held + 1);
        view.reload(&new);
        view.gate().wait_arrived(held + 2);
        view.release();
        let mut twin = Viewer::instant(TEXT);
        accepted(&mut twin, "beta");
        twin.reload(&new);
        twin.key("n");
        assert_eq!(view.at(), twin.at());
        assert_eq!(view.cells(), twin.cells());
    }
}
