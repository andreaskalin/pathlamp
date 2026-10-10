//! A search belongs to the document it ran in: its matches are hidden
//! in another document and back with `nav.back`.

use std::fs;
use std::path::PathBuf;

use codeless_command::code;
use codeless_core::Session;
use serde_json::{Value, json};

/// `main.md` links to `other.md`; both hold `needle`, at different
/// offsets.
fn project(name: &str) -> PathBuf {
    let base = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!(
            "codeless-search-docs-{name}-{}",
            std::process::id()
        ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::write(
        base.join("main.md"),
        "# Main\n\nneedle one [go](other.md)\n\nneedle two\n\nneedle three\n",
    )
    .unwrap();
    fs::write(
        base.join("other.md"),
        "# Other\n\nlots of text here, then needle once\n\nand needle again\n",
    )
    .unwrap();
    base
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn searched(name: &str) -> (Session, PathBuf) {
    let base = project(name);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("main.md")}),
    );
    call(&mut session, "search.start", json!({"pattern": "needle"}));
    call(&mut session, "search.accept", json!({}));
    assert_eq!(count(&mut session), 3);
    (session, base)
}

fn count(session: &mut Session) -> usize {
    call(session, "search.matches", json!({}))["matches"]
        .as_array()
        .unwrap()
        .len()
}

fn line(location: &Value) -> u64 {
    location["pos"]["line"].as_u64().unwrap()
}

fn leave_and_return(session: &mut Session, leave: impl FnOnce(&mut Session)) {
    leave(session);
    assert_eq!(count(session), 0, "matches are hidden in the new document");
    call(session, "nav.back", json!({}));
    assert_eq!(count(session), 3, "and back with the document");
    let before = line(&call(session, "session.info", json!({}))["location"]);
    let next = call(session, "search.next", json!({}));
    assert_ne!(line(&next), before, "n continues in the searched document");
}

#[test]
fn following_a_link_hides_the_matches_and_back_shows_them() {
    let (mut session, _) = searched("follow");
    leave_and_return(&mut session, |s| {
        call(s, "nav.follow", json!({"link": "l1"}));
    });
}

#[test]
fn help_open_hides_the_matches_and_back_shows_them() {
    let (mut session, _) = searched("help");
    leave_and_return(&mut session, |s| {
        call(s, "help.open", json!({}));
    });
}

#[test]
fn filter_lines_hides_the_matches_and_back_shows_them() {
    let (mut session, _) = searched("filter");
    leave_and_return(&mut session, |s| {
        call(s, "search.filter_lines", json!({"pattern": "needle"}));
    });
}

#[test]
fn next_in_a_document_with_no_search_of_its_own_is_as_with_no_search() {
    let (mut session, _) = searched("nopattern");
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    let e = session.dispatch("search.next", json!({})).unwrap_err();
    assert_eq!(e.code(), code::NOTHING_TO_DO);
    assert_eq!(e.kind(), "search.no_pattern");
}

#[test]
fn clear_in_the_second_document_leaves_the_first_documents_search() {
    let (mut session, _) = searched("clear");
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    call(&mut session, "search.clear", json!({}));
    call(&mut session, "nav.back", json!({}));
    assert_eq!(count(&mut session), 3);
}

#[test]
fn a_search_in_the_second_document_does_not_replace_the_first() {
    let (mut session, _) = searched("both");
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    call(&mut session, "search.start", json!({"pattern": "again"}));
    call(&mut session, "search.accept", json!({}));
    assert_eq!(count(&mut session), 1);
    call(&mut session, "nav.back", json!({}));
    call(&mut session, "nav.back", json!({}));
    assert_eq!(count(&mut session), 3);
}

#[test]
fn a_regenerated_derived_view_does_not_keep_the_old_views_matches() {
    let (mut session, _) = searched("regen");
    call(
        &mut session,
        "search.filter_lines",
        json!({"pattern": "needle"}),
    );
    call(&mut session, "search.start", json!({"pattern": "two"}));
    call(&mut session, "search.accept", json!({}));
    assert_eq!(count(&mut session), 1);
    call(
        &mut session,
        "search.filter_lines",
        json!({"pattern": "needle"}),
    );
    assert_eq!(count(&mut session), 0);
}

#[test]
fn a_new_revision_of_the_document_does_not_show_the_old_revisions_matches() {
    let base = project("revision");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    call(&mut session, "search.start", json!({"pattern": "md"}));
    call(&mut session, "search.accept", json!({}));
    assert_eq!(count(&mut session), 2);
    let before = call(&mut session, "doc.info", json!({}))["revision"].clone();
    call(
        &mut session,
        "dir.sort",
        json!({"by": "name", "reverse": true}),
    );
    let after = call(&mut session, "doc.info", json!({}))["revision"].clone();
    assert_ne!(before, after, "sorting gives the listing a new revision");
    assert_eq!(count(&mut session), 0);
}
