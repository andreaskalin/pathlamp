//! The source of the match that a search has led to, for a view that brings
//! all of it onto the screen (release 5, search-shows-a-far-hit):
//! `SearchTrail::led_to` to `led_end`, which is no command.

use pathlamp_core::Session;
use serde_json::{Value, json};

const TEXT: &str = "a needle\nand a neeeedle\n";

/// Runs `method`, and returns the text the search has led to with it.
#[track_caller]
fn led(session: &mut Session, method: &str, params: Value) -> String {
    let done = session.dispatch(method, params);
    done.unwrap_or_else(|e| panic!("{method}: {e}"));
    let trail = session.search_trail();
    assert_eq!(trail.led, Some(session.moved_generation()), "{method}");
    let text = session.current_plain().unwrap().text.text();
    text[trail.led_to..trail.led_end].to_owned()
}

#[test]
fn each_way_to_a_match_tells_where_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    std::fs::write(&path, TEXT).unwrap();
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let start = json!({ "pattern": "ne+dle", "mode": "regex" });
    let none = || json!({});
    assert_eq!(led(&mut session, "search.start", start), "needle");
    assert_eq!(led(&mut session, "search.next", none()), "neeeedle");
    assert_eq!(led(&mut session, "search.prev", none()), "needle");
    let update = json!({ "pattern": "need" });
    assert_eq!(led(&mut session, "search.update", update), "need");
    assert_eq!(led(&mut session, "search.accept", none()), "need");
}

#[test]
fn a_reload_moves_the_end_with_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    std::fs::write(&path, TEXT).unwrap();
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let start = json!({ "pattern": "needle" });
    assert_eq!(led(&mut session, "search.start", start), "needle");
    std::fs::write(&path, format!("one more line\n{TEXT}")).unwrap();
    assert_eq!(led(&mut session, "doc.reload", json!({})), "needle");
}
