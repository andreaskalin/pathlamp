//! `search.clear` while a search is in progress is of that search, not of
//! the last accepted one of the document.

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn highlighted(session: &mut Session) -> usize {
    let found = call(session, "search.matches", json!({}));
    found["matches"].as_array().unwrap().len()
}

/// A file with `zz` accepted (3 matches), and `yy` (2) in progress with its
/// highlights cleared.
fn cleared_in_progress() -> (tempfile::TempDir, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-in-progress-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("a.txt");
    std::fs::write(&path, "one\nzz\nyy\nzz\nyy\nzz\n").unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "search.start", json!({ "pattern": "zz" }));
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "search.start", json!({ "pattern": "yy" }));
    call(&mut session, "search.clear", json!({}));
    assert_eq!(highlighted(&mut session), 0);
    (dir, session)
}

#[test]
fn abort_gives_back_the_highlights_of_the_accepted_search() {
    let (_dir, mut session) = cleared_in_progress();
    call(&mut session, "search.abort", json!({}));
    assert_eq!(highlighted(&mut session), 3);
}

#[test]
fn accept_leaves_them_cleared_until_a_step() {
    let (_dir, mut session) = cleared_in_progress();
    call(&mut session, "search.accept", json!({}));
    assert_eq!(highlighted(&mut session), 0);
    call(&mut session, "search.next", json!({}));
    assert_eq!(highlighted(&mut session), 2);
}

#[test]
fn an_update_and_a_step_show_the_matches_again() {
    for (method, params) in [
        ("search.update", json!({ "pattern": "yy" })),
        ("search.next", json!({})),
        ("search.prev", json!({})),
    ] {
        let (_dir, mut session) = cleared_in_progress();
        call(&mut session, method, params);
        assert_eq!(highlighted(&mut session), 2, "{method}");
    }
}
