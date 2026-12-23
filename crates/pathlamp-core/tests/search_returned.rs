//! What the session tells a view of a search begun by command (release 2,
//! format-and-abort-place): which search it is, and whether the location
//! is back where it began. `Session::search_number` and
//! `Session::search_returned` are no commands.

use pathlamp_core::Session;
use serde_json::{Value, json};
use tempfile::TempDir;

/// A session on a file of six lines, at its start, where `one` matches.
fn session() -> (Session, TempDir, Value) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    std::fs::write(&path, "one\ntwo\none\ntwo\none\ntwo\n").unwrap();
    let mut session = Session::new();
    run(&mut session, "doc.open", json!({"path": path}));
    (session, dir, json!(path))
}

fn run(session: &mut Session, method: &str, params: Value) {
    session.dispatch(method, params).unwrap();
}

fn start(session: &mut Session, pattern: &str) -> u64 {
    run(session, "search.start", json!({"pattern": pattern}));
    session.search_number().unwrap()
}

#[test]
fn a_search_without_a_match_or_cancelled_has_returned() {
    let (mut session, _dir, _) = session();
    assert_eq!(session.search_returned(), None);
    let number = start(&mut session, "two");
    assert_eq!(session.search_returned(), None);
    run(&mut session, "search.update", json!({"pattern": "nothing"}));
    assert_eq!(session.search_returned(), Some(number));
    run(&mut session, "search.update", json!({"pattern": "two"}));
    assert_eq!(session.search_returned(), None);
    run(&mut session, "search.abort", json!({}));
    assert_eq!(session.search_returned(), Some(number));
    assert_eq!(session.search_number(), None);
}

#[test]
fn a_match_where_the_search_began_is_no_return() {
    let (mut session, _dir, _) = session();
    start(&mut session, "one");
    assert_eq!(session.search_returned(), None);
    run(&mut session, "search.next", json!({}));
    run(&mut session, "search.prev", json!({}));
    assert_eq!(session.search_returned(), None);
    run(&mut session, "search.accept", json!({}));
    assert_eq!(session.search_returned(), None);
}

#[test]
fn a_jump_to_where_the_search_began_is_no_return_and_a_reload_is_no_move() {
    let (mut session, _dir, path) = session();
    let number = start(&mut session, "nothing");
    run(&mut session, "doc.reload", json!({}));
    assert_eq!(session.search_returned(), Some(number));
    assert_eq!(session.search_number(), Some(number));
    run(&mut session, "nav.goto", json!({"path": path, "line": 1}));
    assert_eq!(session.search_returned(), None);
    assert_eq!(session.search_number(), Some(number));
}

#[test]
fn a_search_over_one_in_progress_has_its_number_and_one_after_it_another() {
    let (mut session, _dir, _) = session();
    let first = start(&mut session, "two");
    assert_eq!(start(&mut session, "one"), first);
    run(&mut session, "search.abort", json!({}));
    assert_ne!(start(&mut session, "two"), first);
}
