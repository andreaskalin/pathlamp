//! A search begun in a directory that is filtered while the search is in
//! progress: where `search.abort` goes.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, current, outside};
use serde_json::{Value, json};

/// A directory of sixty files with a search for `f5` begun at line 40 in
/// a view from line 30, then filtered to the ten entries `f10` to `f19`.
/// Returns the place the search began at.
fn searching_filtered() -> (tempfile::TempDir, Session, Value) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-filtered-search-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    for n in 1..=60 {
        std::fs::write(root.join(format!("f{n:02}")), "").unwrap();
    }
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({ "path": root }));
    call(
        &mut session,
        "nav.update",
        json!({"line": 40, "top_line": 30}),
    );
    let start = current(&mut session);
    assert_eq!(start["pos"]["line"], 40);
    call(&mut session, "search.start", json!({"pattern": "f5"}));
    assert_ne!(current(&mut session), start, "the search moved");
    call(&mut session, "dir.filter", json!({"text": "f1"}));
    (dir, session, start)
}

#[test]
fn abort_after_a_filter_was_set_and_cleared_restores_the_place_and_view() {
    let (_dir, mut session, start) = searching_filtered();
    call(&mut session, "dir.filter", json!({"text": ""}));

    let reached = call(&mut session, "search.abort", json!({}));

    assert_eq!(reached, start);
    assert_eq!(current(&mut session), start);
}

#[test]
fn abort_while_filtered_goes_to_a_place_in_the_listing() {
    let (_dir, mut session, _) = searching_filtered();

    let reached = call(&mut session, "search.abort", json!({}));

    assert_eq!(current(&mut session), reached);
    assert_eq!(outside(&mut session, &reached), None);
}
