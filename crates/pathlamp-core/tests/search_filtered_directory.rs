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

/// The name on the line of `location` in the listing.
fn entry(session: &mut Session, location: &Value) -> String {
    let line = location["pos"]["line"].as_u64().unwrap();
    let text = call(session, "doc.text", json!({}))["text"].clone();
    let mut names = text.as_str().unwrap().lines();
    names.nth(line as usize - 1).unwrap().to_owned()
}

/// Dotfiles shown while a search is in progress push the entry it began at
/// down, the view with it, and `search.abort` goes back to the entry.
#[test]
fn abort_after_the_listing_changed_goes_back_to_the_entry() {
    let (dir, mut session, start) = searching_filtered();
    call(&mut session, "dir.filter", json!({"text": ""}));
    for n in 1..=5 {
        std::fs::write(dir.path().join(format!(".h{n}")), "").unwrap();
    }
    let entry_left = entry(&mut session, &start);
    call(&mut session, "dir.toggle_hidden", json!({}));

    let reached = call(&mut session, "search.abort", json!({}));

    assert_eq!(entry(&mut session, &reached), entry_left);
    assert_eq!(reached["pos"]["line"], 45);
    assert_eq!(reached["view"]["top_line"], 35);
}

/// Under a filter that shows the entry, the search goes back to it, and
/// accepting records its line in the whole listing.
#[test]
fn a_filter_that_shows_the_entry_keeps_the_search_on_it() {
    let (_dir, mut session, start) = searching_filtered();
    call(&mut session, "dir.filter", json!({"text": "0"}));
    let update = call(&mut session, "search.update", json!({"pattern": "q"}));
    assert_eq!(entry(&mut session, &update["location"]), "f40");

    call(&mut session, "search.update", json!({"pattern": "f5"}));
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "dir.filter", json!({"text": ""}));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["pos"], start["pos"]);
}

/// A search started over one in progress begins where that did, on its
/// entry, also while a filter hides the entry.
#[test]
fn a_second_search_under_a_filter_keeps_the_entry_of_the_first() {
    let (dir, mut session, start) = searching_filtered();
    for n in 1..=4 {
        std::fs::write(dir.path().join(format!(".h{n}")), "").unwrap();
    }
    let hidden = call(&mut session, "search.start", json!({"pattern": "f12"}));
    assert_ne!(entry(&mut session, &hidden["location"]), "f40");
    call(&mut session, "dir.toggle_hidden", json!({}));
    call(&mut session, "dir.filter", json!({"text": ""}));

    let reached = call(&mut session, "search.abort", json!({}));

    assert_eq!(entry(&mut session, &reached), "f40");
    assert_eq!(
        reached["pos"]["line"],
        4 + start["pos"]["line"].as_u64().unwrap()
    );
}
