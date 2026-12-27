//! What the session tells a client of the searches there were (markdown 6,
//! mermaid-source): `Session::search_trail`, which is no command.

use pathlamp_core::{SearchTrail, Session};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A session on a file of six lines, at its start, where `one` matches.
fn session() -> (Session, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    std::fs::write(&path, "one\ntwo\none\ntwo\none\ntwo\n").unwrap();
    let mut session = Session::new();
    run(&mut session, "doc.open", json!({"path": path}));
    (session, dir)
}

fn run(session: &mut Session, method: &str, params: Value) {
    session.dispatch(method, params).unwrap();
}

/// What `method` leaves the trail as, and whether the last move of the
/// location was the one to a match.
fn after(session: &mut Session, method: &str, params: Value) -> (SearchTrail, bool) {
    run(session, method, params);
    let trail = session.search_trail();
    (trail, trail.led == Some(session.moved_generation()))
}

#[test]
fn every_move_to_a_match_is_told_from_any_other_move() {
    let (mut session, dir) = session();
    let session = &mut session;
    let there = json!({"path": dir.path().join("a.txt"), "line": 2});
    assert_eq!(session.search_trail().led, None);
    let is_led = [
        ("search.start", json!({"pattern": "two"}), true),
        ("nav.goto", there, false),
        ("search.update", json!({"pattern": "one"}), true),
        ("search.update", json!({"pattern": "nowhere"}), false),
        ("search.update", json!({"pattern": "two"}), true),
        ("search.next", json!({}), true),
        ("search.accept", json!({}), true),
        ("nav.back", json!({}), false),
        ("nav.forward", json!({}), false),
        ("search.prev", json!({}), true),
        ("search.clear", json!({}), false),
        ("search.next", json!({}), true),
        ("search.start", json!({"pattern": "one"}), true),
        ("search.abort", json!({}), false),
    ];
    for (step, (method, params, led)) in is_led.into_iter().enumerate() {
        let (_, now) = after(session, method, params);
        assert_eq!(now, led, "{step}: {method}");
    }
}

/// Begun, given up, another pattern and cleared: each is told, and nothing
/// else changes with it.
#[test]
fn a_search_begun_given_up_or_cleared_and_another_pattern_are_counted() {
    let (mut session, _dir) = session();
    let session = &mut session;
    let mut last = session.search_trail();
    assert_eq!(last.begun, None);
    let mut step = |method: &str, params: Value| {
        let was = last;
        last = after(session, method, params).0;
        let more = |now: u64, was: u64| now.checked_sub(was).unwrap();
        (
            last.begun != was.begun,
            last.begun.is_some(),
            more(last.patterns, was.patterns),
            more(last.aborts, was.aborts),
            more(last.clears, was.clears),
        )
    };
    let two = || json!({"pattern": "two"});
    let begins = (true, true, 0, 0, 0);
    let stays = (false, true, 0, 0, 0);
    assert_eq!(step("search.start", two()), begins);
    assert_eq!(step("search.next", json!({})), stays);
    assert_eq!(step("search.update", two()), stays, "the same pattern");
    let another = (false, true, 1, 0, 0);
    assert_eq!(step("search.update", json!({"pattern": "one"})), another);
    let clears = (false, true, 0, 0, 1);
    assert_eq!(step("search.clear", json!({})), clears);
    let (begun, on, ..) = step("search.start", two());
    assert!(begun && on, "over a search in progress");
    let given_up = (true, false, 0, 1, 0);
    assert_eq!(step("search.abort", json!({})), given_up);
    assert_eq!(step("search.start", two()), begins);
    let accepted = (true, false, 0, 0, 0);
    assert_eq!(step("search.accept", json!({})), accepted);
}

/// The place of the match is not the reader's, who goes on from it, and it is
/// found again in the text of a reload; when it is gone none is told.
#[test]
fn the_match_led_to_is_where_it_was_whatever_the_reader_does_since() {
    let (mut session, dir) = session();
    let session = &mut session;
    let place = |session: &Session| {
        let trail = session.search_trail();
        trail.led.map(|_| trail.led_to)
    };
    run(session, "search.start", json!({"pattern": "wo"}));
    assert_eq!(place(session), Some(5));
    run(session, "search.accept", json!({}));
    run(session, "nav.update", json!({"line": 5}));
    assert_eq!(place(session), Some(5));
    let path = dir.path().join("a.txt");
    for (text, at) in [
        ("zero\none\ntwo\nthree\none\ntwo\n", Some(10)),
        ("one\nthree\none\n", None),
    ] {
        std::fs::write(&path, text).unwrap();
        run(session, "doc.reload", json!({}));
        assert_eq!(place(session), at, "{text:?}");
    }
    run(session, "search.start", json!({"pattern": "three"}));
    assert_eq!(place(session), Some(4));
}
