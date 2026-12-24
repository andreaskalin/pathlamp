//! What is right already about the direction of `search.next`
//! (`search_direction.rs`), and is to stay so.

use std::fs;

use pathlamp_core::Session;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Forty lines, `needle` on lines 5, 15, 25 and 35.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            5 | 15 | 25 | 35 => format!("needle {n}\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn at(line: usize) -> (Session, TempDir) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-direction-guards-")
        .tempdir()
        .unwrap();
    let path = fs::canonicalize(dir.path()).unwrap().join("a.txt");
    fs::write(&path, text()).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "nav.update", json!({ "line": line }));
    (session, dir)
}

fn start(session: &mut Session, direction: &str) {
    call(
        session,
        "search.start",
        json!({ "pattern": "needle", "direction": direction }),
    );
}

fn line(session: &mut Session, method: &str) -> u64 {
    call(session, method, json!({}))["pos"]["line"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_backward_search_given_up_leaves_the_direction_forward() {
    let (mut session, _dir) = at(22);
    start(&mut session, "forward");
    call(&mut session, "search.accept", json!({}));
    start(&mut session, "backward");
    call(&mut session, "search.abort", json!({}));

    assert_eq!(line(&mut session, "search.next"), 35);
    assert_eq!(line(&mut session, "search.prev"), 25);
}

#[test]
fn a_forward_search_accepted_after_a_backward_one_makes_next_go_forward() {
    let (mut session, _dir) = at(22);
    start(&mut session, "backward");
    call(&mut session, "search.accept", json!({}));
    start(&mut session, "forward");
    call(&mut session, "search.accept", json!({}));

    // The forward search from 15 finds the match it is on.
    assert_eq!(line(&mut session, "search.next"), 25);
    assert_eq!(line(&mut session, "search.next"), 35);
}

/// `search.next` while a search is in progress is left as it is.
#[test]
fn next_during_a_backward_search_goes_forward() {
    let (mut session, _dir) = at(22);
    start(&mut session, "backward");

    assert_eq!(line(&mut session, "search.next"), 25);
}

#[test]
fn next_during_a_backward_search_over_an_accepted_forward_one_goes_forward() {
    let (mut session, _dir) = at(22);
    start(&mut session, "forward");
    call(&mut session, "search.accept", json!({}));
    start(&mut session, "backward");

    // The backward search is at 15.
    assert_eq!(line(&mut session, "search.next"), 25);
}
