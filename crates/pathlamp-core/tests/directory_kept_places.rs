//! The places kept of a directory whose listing is reduced for a while,
//! by a filter or a collapsed folder, beyond Back and Forward: what the
//! reader did there meanwhile, a document closed, and a search.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, current, outside};
use serde_json::{Value, json};

/// The folder `a/` of thirty files `x01` to `x30`, and the files `y1` and
/// `y2` beside it; its listing open with `a/` expanded.
fn expanded() -> (tempfile::TempDir, String, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-kept-places-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    std::fs::create_dir(root.join("a")).unwrap();
    for n in 1..=30 {
        std::fs::write(root.join(format!("a/x{n:02}")), "").unwrap();
    }
    for name in ["y1", "y2"] {
        std::fs::write(root.join(name), "").unwrap();
    }
    let root = root.to_string_lossy().into_owned();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({ "path": root }));
    call(&mut session, "dir.expand", json!({"path": "a"}));
    (dir, root, session)
}

fn cursor(session: &mut Session, line: usize, top_line: usize) {
    let at = json!({"line": line, "top_line": top_line});
    call(session, "nav.update", at);
}

fn goto(session: &mut Session, path: &str, line: usize) {
    call(session, "nav.goto", json!({"path": path, "line": line}));
}

fn filter(session: &mut Session, text: &str) {
    call(session, "dir.filter", json!({ "text": text }));
}

fn line(location: &Value) -> u64 {
    location["pos"]["line"].as_u64().unwrap()
}

/// The current location, which is a place in the listing.
fn here(session: &mut Session) -> Value {
    let here = current(session);
    assert_eq!(outside(session, &here), None);
    here
}

/// The history is the listing at line 25, and at line 1, where the session
/// is; filtered to `a/` and the ten files `x10` to `x19`.
fn left_and_filtered() -> (tempfile::TempDir, String, Session) {
    let (dir, root, mut session) = expanded();
    cursor(&mut session, 25, 20);
    goto(&mut session, &root, 1);
    filter(&mut session, "x1");
    (dir, root, session)
}

#[test]
fn an_entry_left_after_the_cursor_was_moved_under_a_filter_is_the_place_moved_to() {
    let (_dir, _root, mut session) = left_and_filtered();
    let reached = call(&mut session, "nav.back", json!({}));
    assert_eq!(line(&reached), 11, "the last line");
    cursor(&mut session, 4, 1);
    call(&mut session, "nav.forward", json!({}));
    filter(&mut session, "");

    let reached = call(&mut session, "nav.back", json!({}));

    assert_eq!(line(&reached), 4, "{reached}");
}

#[test]
fn a_scroll_reported_at_the_place_shown_does_not_move_the_entry() {
    let (_dir, _root, mut session) = left_and_filtered();
    call(&mut session, "nav.back", json!({}));
    cursor(&mut session, 11, 3);
    call(&mut session, "nav.forward", json!({}));
    filter(&mut session, "");

    let reached = call(&mut session, "nav.back", json!({}));

    assert_eq!(line(&reached), 25, "{reached}");
    assert_eq!(reached["view"]["top_line"], 20, "{reached}");
}

#[test]
fn a_document_closed_over_a_filtered_directory_leaves_a_place_in_the_listing() {
    let (_dir, _root, mut session) = left_and_filtered();
    call(&mut session, "nav.back", json!({}));
    call(&mut session, "help.open", json!({}));

    let help = session.current_document().unwrap().path.clone();
    call(&mut session, "doc.close", json!({ "path": help }));

    assert_eq!(line(&here(&mut session)), 11);
}

#[test]
fn abort_after_a_folder_was_collapsed_and_expanded_restores_the_place_and_view() {
    let (_dir, _root, mut session) = expanded();
    cursor(&mut session, 25, 20);
    let start = current(&mut session);
    call(&mut session, "search.start", json!({"pattern": "y"}));
    call(&mut session, "dir.collapse", json!({"path": "a"}));
    call(&mut session, "search.update", json!({"pattern": "none"}));
    assert_eq!(line(&here(&mut session)), 3, "the last line");
    call(&mut session, "dir.expand", json!({"path": "a"}));

    let reached = call(&mut session, "search.abort", json!({}));

    assert_eq!(reached, start);
}

#[test]
fn a_search_accepted_under_a_filter_records_the_place_it_began_at() {
    let (_dir, _root, mut session) = expanded();
    cursor(&mut session, 25, 20);
    call(&mut session, "search.start", json!({"pattern": "x15"}));
    filter(&mut session, "x1");
    call(&mut session, "search.accept", json!({}));
    call(&mut session, "nav.back", json!({}));
    assert_eq!(line(&here(&mut session)), 11, "the last line");
    call(&mut session, "nav.forward", json!({}));
    filter(&mut session, "");

    let reached = call(&mut session, "nav.back", json!({}));

    assert_eq!(line(&reached), 25, "{reached}");
}

/// `dir.open` lists every folder collapsed.
#[test]
fn an_entry_is_kept_when_the_directory_is_opened_again_with_its_folders_collapsed() {
    for close in [false, true] {
        let (_dir, root, mut session) = expanded();
        cursor(&mut session, 25, 20);
        goto(&mut session, &format!("{root}/y1"), 1);
        if close {
            call(&mut session, "doc.close", json!({ "path": root }));
        }
        call(&mut session, "dir.open", json!({ "path": root }));
        call(&mut session, "nav.back", json!({"count": 2}));
        assert_eq!(line(&here(&mut session)), 3, "the last line");
        call(&mut session, "nav.forward", json!({"count": 2}));
        call(&mut session, "dir.expand", json!({"path": "a"}));

        let reached = call(&mut session, "nav.back", json!({"count": 2}));

        assert_eq!(line(&reached), 25, "closed: {close}, {reached}");
    }
}

/// The search begins at the last line, where an entry at line 25 was
/// brought within the listing.
#[test]
fn a_search_begun_at_a_place_brought_within_goes_back_to_the_entry() {
    for end in ["search.abort", "search.accept"] {
        let (_dir, _root, mut session) = left_and_filtered();
        call(&mut session, "nav.back", json!({}));
        let started = call(&mut session, "search.start", json!({"pattern": "x17"}));
        assert_eq!(line(&started["location"]), 9);
        filter(&mut session, "");

        let mut reached = call(&mut session, end, json!({}));
        if end == "search.accept" {
            reached = call(&mut session, "nav.back", json!({}));
        }

        assert_eq!(line(&reached), 25, "{end}: {reached}");
        assert_eq!(reached["view"]["top_line"], 20, "{end}: {reached}");
    }
}

/// Leaves the place the session is at for the entry after it, clears the
/// filter there, and returns the line Back then reaches.
fn line_once_cleared(session: &mut Session) -> u64 {
    call(session, "nav.forward", json!({}));
    filter(session, "");
    line(&call(session, "nav.back", json!({})))
}

#[test]
fn a_cursor_moved_away_and_back_to_the_place_shown_was_moved() {
    let (_dir, _root, mut session) = left_and_filtered();
    call(&mut session, "nav.back", json!({}));
    cursor(&mut session, 4, 1);
    cursor(&mut session, 11, 3);

    assert_eq!(line_once_cleared(&mut session), 11);
}

/// The filter leaves one line, which is also where the entry at line 25
/// would be shown.
#[test]
fn a_cursor_moved_before_the_filter_was_set_was_moved() {
    let (_dir, root, mut session) = expanded();
    cursor(&mut session, 25, 20);
    goto(&mut session, &format!("{root}/y2"), 1);
    call(&mut session, "nav.back", json!({}));
    cursor(&mut session, 32, 28);
    filter(&mut session, "y1");
    call(&mut session, "dir.enter", json!({}));
    call(&mut session, "dir.open", json!({ "path": root }));

    let reached = call(&mut session, "nav.back", json!({"count": 2}));

    assert_eq!(line(&reached), 1, "{reached}");
}

#[test]
fn a_filter_changed_or_cleared_at_the_place_shown_does_not_move_the_entry() {
    for texts in [&["y", "x2", "x1"][..], &["x0"], &[""], &["y", ""]] {
        let (_dir, _root, mut session) = left_and_filtered();
        call(&mut session, "nav.back", json!({}));
        for text in texts {
            filter(&mut session, text);
        }

        assert_eq!(line_once_cleared(&mut session), 25, "{texts:?}");
    }
}

/// A search moves the cursor to its match; without one, or aborted, it is
/// where the search began.
#[test]
fn a_search_that_is_back_where_it_began_does_not_move_the_entry() {
    for end in [
        ("search.update", json!({"pattern": "no"})),
        ("search.abort", json!({})),
    ] {
        let (_dir, _root, mut session) = left_and_filtered();
        call(&mut session, "nav.back", json!({}));
        call(&mut session, "search.start", json!({"pattern": "x17"}));

        call(&mut session, end.0, end.1);

        assert_eq!(line(&here(&mut session)), 11);
        assert_eq!(line_once_cleared(&mut session), 25, "{}", end.0);
    }
}
