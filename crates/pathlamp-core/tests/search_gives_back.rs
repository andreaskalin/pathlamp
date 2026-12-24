//! A search that is not accepted leaves the last accepted one as it was
//! (release 2, search-prompt-gives-back): after `search.abort`,
//! `search.next`, `search.prev` and `search.matches` answer as they did
//! before `search.start`. By command.

use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};
use tempfile::TempDir;

/// `zz` on lines 5, 15, 25 and 35 (and within `zzz` on line 22), `ZZ` on
/// line 12, `yy` on lines 8 and 18.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            5 | 15 | 25 | 35 => format!("zz here {n}\n"),
            8 | 18 => format!("yy here {n}\n"),
            12 => "ZZ caps\n".to_owned(),
            22 => "azzz inside\n".to_owned(),
            _ => format!("row {n}\n"),
        })
        .collect()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn documents() -> (TempDir, PathBuf, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-gives-back-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (a, b) = (root.join("a.txt"), root.join("b.txt"));
    std::fs::write(&a, text()).unwrap();
    std::fs::write(&b, text()).unwrap();
    (dir, a, b)
}

/// What came before the search that is given up.
#[derive(Debug, Clone, Copy)]
enum Before {
    Nothing,
    Accepted(&'static str),
    /// Accepted and then `search.clear`.
    Cleared,
}

const ACCEPTED: [&str; 5] = [
    r#"{"pattern":"zz"}"#,
    r#"{"pattern":"zz","direction":"backward"}"#,
    r#"{"pattern":"ZZ","case":"sensitive"}"#,
    r#"{"pattern":"zz","word":true}"#,
    r#"{"pattern":"^z+ ","mode":"regex"}"#,
];

fn search(session: &mut Session, params: &str) {
    call(
        session,
        "search.start",
        serde_json::from_str(params).unwrap(),
    );
    call(session, "search.accept", json!({}));
}

fn session(before: Before) -> (Session, TempDir, PathBuf, PathBuf) {
    let (dir, a, b) = documents();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": a }));
    match before {
        Before::Nothing => {}
        Before::Accepted(params) => search(&mut session, params),
        Before::Cleared => {
            search(&mut session, ACCEPTED[0]);
            call(&mut session, "search.clear", json!({}));
        }
    }
    call(&mut session, "nav.update", json!({ "line": 1 }));
    (session, dir, a, b)
}

/// Where `search.next` or `search.prev` goes, or why not.
fn step(session: &mut Session, method: &str) -> Value {
    match session.dispatch(method, json!({})) {
        Ok(at) => json!([at["pos"]["line"], at["pos"]["col"], at["wrapped"]]),
        Err(error) => json!(error.kind()),
    }
}

/// The highlights, three steps from the first line, and the highlights
/// the steps leave.
fn memory(session: &mut Session) -> Value {
    let highlights = call(session, "search.matches", json!({}));
    call(session, "nav.update", json!({ "line": 1 }));
    let steps = [
        step(session, "search.next"),
        step(session, "search.next"),
        step(session, "search.prev"),
    ];
    let after = call(session, "search.matches", json!({}));
    json!({ "highlights": highlights, "steps": steps, "after": after })
}

/// What a search given up does between `search.start` and `search.abort`.
const GIVEN_UP: [&[(&str, &str)]; 6] = [
    &[("search.start", r#"{"pattern":""}"#)],
    &[("search.start", r#"{"pattern":"yy"}"#)],
    &[("search.start", r#"{"pattern":"nothing"}"#)],
    &[
        ("search.start", r#"{"pattern":"yy","mode":"regex"}"#),
        ("search.update", r#"{"pattern":"("}"#),
    ],
    &[
        ("search.start", r#"{"pattern":"y","direction":"backward"}"#),
        ("search.update", r#"{"pattern":"yy"}"#),
        ("search.next", "{}"),
        ("search.prev", "{}"),
    ],
    &[
        ("search.start", r#"{"pattern":"yy"}"#),
        ("search.start", r#"{"pattern":"row","case":"sensitive"}"#),
    ],
];

fn assert_given_back(before: Before) {
    for given_up in GIVEN_UP {
        let (mut alone, ..) = session(before);
        let (mut searched, ..) = session(before);
        for (method, params) in given_up {
            call(&mut searched, method, serde_json::from_str(params).unwrap());
        }
        call(&mut searched, "search.abort", json!({}));
        // The documents differ in their directory only, which `memory`
        // does not hold.
        assert_eq!(
            memory(&mut searched),
            memory(&mut alone),
            "{before:?} then {given_up:?}"
        );
    }
}

#[test]
fn abort_gives_back_the_accepted_search_with_its_mode_case_and_word() {
    for params in ACCEPTED {
        assert_given_back(Before::Accepted(params));
    }
}

#[test]
fn abort_with_no_search_before_leaves_no_pattern() {
    assert_given_back(Before::Nothing);
}

#[test]
fn abort_after_search_clear_leaves_the_highlights_cleared_and_the_pattern_kept() {
    assert_given_back(Before::Cleared);
}

#[test]
fn a_start_that_fails_over_a_search_in_progress_gives_back_the_accepted_one() {
    let before = Before::Accepted(ACCEPTED[0]);
    let (mut alone, ..) = session(before);
    let (mut searched, ..) = session(before);
    call(&mut searched, "search.start", json!({ "pattern": "yy" }));

    let failed = searched.dispatch("search.start", json!({ "pattern": "(", "mode": "regex" }));

    assert_eq!(failed.unwrap_err().kind(), "search.invalid_pattern");
    assert_eq!(memory(&mut searched), memory(&mut alone));
}

#[test]
fn abort_in_another_document_gives_back_the_search_of_the_one_searched() {
    let before = Before::Accepted(ACCEPTED[0]);
    let (mut alone, ..) = session(before);
    let (mut searched, _dir, _, b) = session(before);
    call(&mut searched, "search.start", json!({ "pattern": "yy" }));
    call(&mut searched, "nav.goto", json!({ "path": b }));

    call(&mut searched, "search.abort", json!({}));
    call(&mut searched, "nav.back", json!({}));

    assert_eq!(memory(&mut searched), memory(&mut alone));
}

#[test]
fn a_search_started_in_another_document_gives_back_the_one_left_running() {
    let before = Before::Accepted(ACCEPTED[0]);
    let (mut alone, ..) = session(before);
    let (mut searched, _dir, _, b) = session(before);
    call(&mut searched, "search.start", json!({ "pattern": "yy" }));
    call(&mut searched, "nav.goto", json!({ "path": b }));

    call(&mut searched, "search.start", json!({ "pattern": "row" }));
    call(&mut searched, "search.abort", json!({}));
    call(&mut searched, "nav.back", json!({}));

    assert_eq!(memory(&mut searched), memory(&mut alone));
}

#[test]
fn each_document_keeps_its_own_search_after_an_abort() {
    let (dir, a, b) = documents();
    let build = |given_up: bool| {
        let mut session = Session::new();
        call(&mut session, "doc.open", json!({ "path": b }));
        search(&mut session, r#"{"pattern":"ZZ","case":"sensitive"}"#);
        call(&mut session, "nav.goto", json!({ "path": a }));
        search(&mut session, ACCEPTED[0]);
        if given_up {
            call(&mut session, "search.start", json!({ "pattern": "yy" }));
            call(&mut session, "nav.goto", json!({ "path": b }));
            call(&mut session, "search.abort", json!({}));
            call(&mut session, "nav.goto", json!({ "path": a }));
        }
        let of_a = memory(&mut session);
        call(&mut session, "nav.goto", json!({ "path": b }));
        [of_a, memory(&mut session)]
    };
    assert_eq!(build(true), build(false));
    drop(dir);
}

#[test]
fn the_descriptions_of_next_and_abort_say_that_the_accepted_search_stays() {
    let mut session = Session::new();
    let discovered = call(&mut session, "rpc.discover", json!({}));
    let methods = discovered["methods"].as_array().unwrap();
    for name in ["search.next", "search.abort"] {
        let method = methods.iter().find(|m| m["name"] == name).unwrap();
        let description = method["description"].as_str().unwrap();
        assert!(description.contains("accepted"), "{name}: {description}");
    }
}
