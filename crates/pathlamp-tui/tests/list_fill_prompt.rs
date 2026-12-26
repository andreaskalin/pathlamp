//! `sym.references` and `sym.definition` typed at the `:` prompt while
//! the project is indexed are asked again when the index is ready, as
//! when a key asks them: see `list_fill_common`.

mod list_fill_common;

use list_fill_common::*;
use serde_json::json;

/// Types `line` in the usual project and waits for the index.
#[track_caller]
fn typed(line: &str, document: &str, partial: &[&str], complete: &[&str], told: &str) {
    let mut f = fixture();
    f.command(line);
    let shown = f.later("doc.text", json!({}));
    f.until_indexed();
    assert_lines(&lines_of(&answered(&shown)), partial);
    assert_eq!(f.current(), document);
    assert_lines(&f.lines(), complete);
    let status = f.status();
    assert!(status.contains(told), "{status}");
}

#[test]
fn references_typed_at_the_prompt_with_lines_are_filled_in() {
    typed(
        "sym.references name=helper",
        &list("references", "helper"),
        &["main.rs:4:", "(indexing: there may be more references)"],
        &["main.rs:4:", "other.rs:2:"],
        "indexed: 2 references",
    );
}

#[test]
fn references_typed_at_the_prompt_with_none_yet_are_filled_in() {
    typed(
        "sym.references name=leaf",
        &list("references", "leaf"),
        &["no references to leaf yet (indexing)"],
        &["other.rs:3:"],
        "indexed: 1 reference",
    );
}

/// The one definition in the open documents is followed; the index
/// brings another, and the list of both is shown, as after `g d`.
#[test]
fn a_definition_typed_at_the_prompt_and_followed_is_listed_when_there_are_more() {
    let mut f = fixture();
    let before = f.history_len();
    f.command("sym.definition name=main");
    let shown = f.later("session.info", json!({}));
    f.until_indexed();
    assert_eq!(place_of(&answered(&shown)), ("main.rs".to_owned(), 3));
    assert_eq!(f.current(), list("definition", "main"));
    assert_lines(&f.lines(), &["main.rs:3:", "other.rs:6:"]);
    let status = f.status();
    assert!(status.contains("indexed: 2 definitions"), "{status}");
    // The definition followed, then the list, as `g d` leaves them.
    assert_eq!(f.history_len(), before + 2);
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 3));
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}

#[test]
fn a_list_of_definitions_typed_at_the_prompt_is_filled_in() {
    let mut f = two_open();
    let before = f.history_len();
    f.command("sym.definition name=main");
    let shown = f.later("doc.text", json!({}));
    f.until_indexed();
    assert_lines(&lines_of(&answered(&shown)), &["main.rs:3:", "zz.rs:5:"]);
    assert_eq!(f.current(), list("definition", "main"));
    assert_lines(&f.lines(), &["main.rs:3:", "other.rs:6:", "zz.rs:5:"]);
    let status = f.status();
    assert!(status.contains("indexed: 3 definitions"), "{status}");
    assert_eq!(f.history_len(), before + 1);
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}
