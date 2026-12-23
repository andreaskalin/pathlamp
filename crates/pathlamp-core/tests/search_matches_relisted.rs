//! The matches of a search in a directory that is listed again after its
//! files changed: offsets in the listing there is now.

mod places_support;

use pathlamp_core::Session;
use places_support::call;
use serde_json::{Value, json};

/// A directory of thirty files, searched for `f2` with the search
/// accepted, then left with its first file only.
fn searched_then_emptied() -> (tempfile::TempDir, String, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-relisted-matches-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let name = |n: usize| root.join(format!("f{n:02}"));
    (1..=30).for_each(|n| std::fs::write(name(n), "").unwrap());
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({ "path": root }));
    call(&mut session, "search.start", json!({"pattern": "f2"}));
    call(&mut session, "search.accept", json!({}));
    assert!(!matches(&mut session).is_empty());
    (2..=30).for_each(|n| std::fs::remove_file(name(n)).unwrap());
    let root = root.to_string_lossy().into_owned();
    (dir, root, session)
}

fn matches(session: &mut Session) -> Vec<Value> {
    let found = call(session, "search.matches", json!({}));
    found["matches"].as_array().unwrap().clone()
}

/// Every match ends within the text of the current document.
fn assert_matches_within(session: &mut Session) {
    let length = session.current_document().unwrap().text.text().len();
    for found in matches(session) {
        let end = found["range"]["end"]["offset"].as_u64().unwrap();
        assert!(end <= length as u64, "past {length}: {found}");
    }
}

#[test]
fn the_matches_of_the_current_directory_opened_again_lie_within_it() {
    let (_dir, root, mut session) = searched_then_emptied();

    call(&mut session, "dir.open", json!({ "path": root }));

    assert_matches_within(&mut session);
}

#[test]
fn the_matches_of_a_directory_left_and_opened_again_lie_within_it() {
    let (_dir, root, mut session) = searched_then_emptied();
    call(
        &mut session,
        "doc.open",
        json!({"path": format!("{root}/f01")}),
    );

    call(&mut session, "dir.up", json!({}));

    assert_eq!(session.current_document().unwrap().path, root);
    assert_matches_within(&mut session);
}
