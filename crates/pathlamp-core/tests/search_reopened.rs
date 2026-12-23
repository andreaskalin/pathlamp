//! A search in progress whose document gets another text without
//! `doc.reload`: it goes on in the new text as it does over a reload.

mod places_support;

use pathlamp_core::Session;
use places_support::{assert_all_within, call, current};
use serde_json::{Value, json};

fn rows(from: usize, to: usize) -> String {
    (from..=to).map(|l| format!("row {l}\n")).collect()
}

/// A file of sixty lines with a search for `row 2` begun at line 30, the
/// file then written as `text` and read again by `again`.
fn searched_then(text: &str, again: fn(&mut Session, &str)) -> (tempfile::TempDir, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-reopened-")
        .tempdir()
        .unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap().join("f.txt");
    std::fs::write(&path, rows(1, 60)).unwrap();
    let path = path.to_string_lossy().into_owned();
    let mut session = Session::new();
    call(&mut session, "nav.goto", json!({"path": path, "line": 30}));
    call(&mut session, "search.start", json!({"pattern": "row 2"}));
    std::fs::write(&path, text).unwrap();
    again(&mut session, &path);
    (dir, session)
}

fn reload(session: &mut Session, _: &str) {
    call(session, "doc.reload", json!({}));
}

fn reopen(session: &mut Session, path: &str) {
    call(session, "doc.close", json!({"path": path}));
    call(session, "doc.open", json!({"path": path}));
}

fn matches(session: &mut Session) -> Vec<Value> {
    let found = call(session, "search.matches", json!({}));
    found["matches"].as_array().unwrap().clone()
}

fn start_line(session: &Session) -> usize {
    session.search_start().unwrap().pos.line
}

#[test]
fn an_unchanged_file_opened_again_keeps_the_matches_and_the_current_one() {
    let (_dir, mut session) = searched_then(&rows(1, 60), reopen);

    // Lines 2 and 20 to 29.
    assert_eq!(matches(&mut session).len(), 11);
    let reached = call(&mut session, "search.accept", json!({}));

    assert_eq!(reached["pos"]["line"], 2, "round the end: {reached}");
    assert_eq!(current(&mut session), reached);
    let next = call(&mut session, "search.next", json!({}));
    assert_eq!(next["pos"]["line"], 20, "{next}");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["pos"]["line"], 30, "where it began: {back}");
}

/// The start is on a line that the change leaves where it was, so both
/// have the same start.
#[test]
fn a_changed_file_opened_again_has_the_search_a_reload_gives_it() {
    let texts = [
        rows(1, 60),
        rows(1, 40),
        rows(1, 60).replace("row 2\n", "other\n"),
        rows(1, 60) + "row 2 again\n",
        rows(1, 60).replace("row 2", "other"),
    ];
    for text in texts {
        let state = |again| {
            let (_dir, mut session) = searched_then(&text, again);
            let found = matches(&mut session);
            let start = start_line(&session);
            let accepted = session.dispatch("search.accept", json!({}));
            let accepted = accepted.map(|at| at["pos"].clone());
            let next = session.dispatch("search.next", json!({}));
            let next = next.map(|at| at["pos"].clone());
            let errors = |e: pathlamp_core::command::Error| (e.code(), e.kind().to_owned());
            (found, start, accepted.map_err(errors), next.map_err(errors))
        };
        assert_eq!(state(reopen), state(reload), "{text}");
    }
}

/// Where they rightly differ: a reload has the old text and finds the
/// line the search began at again, a file opened again keeps its number.
#[test]
fn after_lines_put_in_above_only_the_start_differs_from_a_reload() {
    let text = format!("new\nnew\nnew\n{}", rows(1, 60));
    let (_reloaded, mut reloaded) = searched_then(&text, reload);
    let (_reopened, mut reopened) = searched_then(&text, reopen);

    assert_eq!(matches(&mut reopened), matches(&mut reloaded));
    assert_eq!((start_line(&reloaded), start_line(&reopened)), (33, 30));
}

#[test]
fn abort_in_a_directory_filtered_during_the_search_goes_to_a_place_within_it() {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-dir-")
        .tempdir()
        .unwrap();
    for n in 10..40 {
        std::fs::write(dir.path().join(format!("f{n}.txt")), "").unwrap();
    }
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": dir.path()}));
    call(
        &mut session,
        "nav.update",
        json!({"line": 25, "top_line": 20}),
    );
    call(&mut session, "search.start", json!({"pattern": "f1"}));
    call(&mut session, "dir.filter", json!({"text": "f12"}));
    assert_eq!(matches(&mut session).len(), 1);

    call(&mut session, "search.abort", json!({}));

    assert_all_within(&mut session);
}
