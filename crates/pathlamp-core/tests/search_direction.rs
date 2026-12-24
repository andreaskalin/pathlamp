//! `search.next` goes on in the direction of the last accepted search
//! of the document and `search.prev` against it, as `n` and `N` do in
//! `less` and vim (P108). `search_direction_guards.rs` has what is
//! right already.

use std::fs;
use std::path::PathBuf;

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

/// A session with `a.txt` current, its cursor on `line`, and `b.txt`
/// beside it.
fn at(line: usize) -> (Session, TempDir, PathBuf, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-direction-")
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let (a, b) = (base.join("a.txt"), base.join("b.txt"));
    fs::write(&a, text()).unwrap();
    fs::write(&b, text()).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": a }));
    go(&mut session, line);
    (session, dir, a, b)
}

fn go(session: &mut Session, line: usize) {
    call(session, "nav.update", json!({ "line": line }));
}

/// Searches for `needle` in `direction` and accepts; the line reached.
fn search(session: &mut Session, direction: &str) -> u64 {
    call(
        session,
        "search.start",
        json!({ "pattern": "needle", "direction": direction }),
    );
    let at = call(session, "search.accept", json!({}));
    at["pos"]["line"].as_u64().unwrap()
}

/// The line `search.next` or `search.prev` reaches, and whether it went
/// round an end.
fn step(session: &mut Session, method: &str, count: usize) -> (u64, bool) {
    let at = call(session, method, json!({ "count": count }));
    (
        at["pos"]["line"].as_u64().unwrap(),
        at["wrapped"].as_bool().unwrap(),
    )
}

#[test]
fn after_a_backward_search_next_goes_back_and_prev_forward_round_the_ends() {
    let (mut session, ..) = at(22);
    assert_eq!(search(&mut session, "backward"), 15);

    assert_eq!(step(&mut session, "search.next", 1), (5, false));
    assert_eq!(step(&mut session, "search.next", 1), (35, true));
    assert_eq!(step(&mut session, "search.prev", 1), (5, true));
    assert_eq!(step(&mut session, "search.prev", 1), (15, false));
}

#[test]
fn after_a_backward_search_a_count_counts_in_the_new_direction() {
    let (mut session, ..) = at(38);
    assert_eq!(search(&mut session, "backward"), 35);

    assert_eq!(step(&mut session, "search.next", 3), (5, false));
    assert_eq!(step(&mut session, "search.next", 2), (25, true));
    assert_eq!(step(&mut session, "search.prev", 2), (5, true));
}

#[test]
fn neither_next_nor_prev_changes_the_direction() {
    let (mut session, ..) = at(30);
    assert_eq!(search(&mut session, "backward"), 25);

    let lines: Vec<u64> = ["prev", "prev", "next", "next", "next"]
        .into_iter()
        .map(|way| step(&mut session, &format!("search.{way}"), 1).0)
        .collect();

    assert_eq!(lines, [35, 5, 35, 25, 15]);
}

#[test]
fn search_clear_keeps_the_direction() {
    let (mut session, ..) = at(22);
    search(&mut session, "backward");
    call(&mut session, "search.clear", json!({}));

    assert_eq!(step(&mut session, "search.next", 1), (5, false));
}

#[test]
fn a_forward_search_given_up_leaves_the_direction_backward() {
    let (mut session, ..) = at(22);
    search(&mut session, "backward");
    call(&mut session, "search.start", json!({ "pattern": "row" }));
    call(&mut session, "search.abort", json!({}));

    assert_eq!(step(&mut session, "search.next", 1), (5, false));
}

#[test]
fn each_document_keeps_the_direction_of_its_own_search() {
    let (mut session, _dir, a, b) = at(22);
    search(&mut session, "backward");
    call(&mut session, "nav.goto", json!({ "path": b }));
    search(&mut session, "forward");
    call(&mut session, "nav.goto", json!({ "path": a, "line": 22 }));

    assert_eq!(step(&mut session, "search.next", 1), (15, false));
}

#[test]
fn a_reload_between_the_search_and_next_keeps_the_direction() {
    let (mut session, _dir, a, _) = at(22);
    search(&mut session, "backward");
    // Three lines put in above: the cursor's line 15 is now line 18.
    fs::write(&a, format!("new\nnew\nnew\n{}", text())).unwrap();
    call(&mut session, "doc.reload", json!({}));
    go(&mut session, 18);

    assert_eq!(step(&mut session, "search.next", 1), (8, false));
}

#[test]
fn a_backward_search_in_progress_over_a_reload_is_backward_when_accepted() {
    let (mut session, _dir, a, _) = at(22);
    call(
        &mut session,
        "search.start",
        json!({ "pattern": "needle", "direction": "backward" }),
    );
    fs::write(&a, format!("{}tail\n", text())).unwrap();
    call(&mut session, "doc.reload", json!({}));
    let accepted = call(&mut session, "search.accept", json!({}));
    assert_eq!(accepted["pos"]["line"], 15);

    assert_eq!(step(&mut session, "search.next", 1), (5, false));
}
