//! `v` begins on a match and waits for the search worker as `n` does
//! (keys-never-wait-for-a-search, release 2).

mod search_held_common;

use search_held_common::*;
use serde_json::json;

/// `/beta` accepted at line 2, the cursor mode off and the cursor line
/// moved to line 5, which has a match in it.
fn on_line_5(view: &mut Viewer) {
    view.run("view.column", json!({ "enabled": false }));
    view.key("/");
    view.type_keys("beta");
    view.key("enter");
    view.keys(&["j", "j", "j"]);
    view.settle();
    assert_eq!(view.line(), 5, "the premise");
}

/// `v` typed with the search held, then `l`.
fn v_waits() -> Viewer {
    let mut view = Viewer::held(TEXT);
    on_line_5(&mut view);
    let held = view.gate().arrived();
    view.close();
    view.key("v");
    view.gate().wait_arrived(held + 1);
    view.key("l");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view
}

#[test]
fn v_waits_for_its_match_and_the_keys_behind_it() {
    let mut twin = Viewer::instant(TEXT);
    on_line_5(&mut twin);
    twin.keys(&["v", "l"]);
    assert_eq!(twin.at()["col"], 10, "the fixture: on `beta`, one further");

    let mut view = v_waits();
    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.seen(), twin.seen());
}

#[test]
fn escape_ends_a_waiting_v_and_leaves_the_mode_off() {
    let mut twin = Viewer::instant(TEXT);
    on_line_5(&mut twin);

    let mut view = v_waits();
    view.key("esc");
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

#[test]
fn a_reload_has_a_waiting_v_look_in_the_new_text() {
    let new = format!("zz 1\n{}", TEXT.replace("alp and beta", "beta, alp and"));
    let mut twin = Viewer::instant(TEXT);
    on_line_5(&mut twin);
    twin.reload(&new);
    twin.keys(&["v", "l"]);

    let mut view = v_waits();
    view.reload(&new);
    view.release();
    assert_eq!(view.seen(), twin.seen());
}
