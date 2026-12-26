//! A name that the index does not find either: the list that said
//! "yet (indexing)" says that there is none, and nothing on the screen
//! still speaks of indexing: see `list_fill_common`.

mod list_fill_common;

use list_fill_common::*;
use serde_json::json;

#[track_caller]
fn ends_as(line: &str, document: &str, yet: &str, at_last: &str) {
    let mut f = fixture();
    let before = f.history_len();
    f.command(line);
    let shown = f.later("doc.text", json!({}));
    f.until_indexed();
    assert_eq!(lines_of(&answered(&shown)), [yet]);
    assert_eq!(f.current(), document);
    assert_eq!(f.lines(), [at_last]);
    let screen = f.screen();
    assert!(
        screen.iter().all(|row| !row.contains("indexing")),
        "{screen:?}"
    );
    assert_eq!(f.history_len(), before + 1);
}

#[test]
fn a_name_with_no_callers_ends_as_no_callers() {
    ends_as(
        "sym.callers name=nothing",
        &list("callers", "nothing"),
        "no callers of nothing yet (indexing)",
        "no callers of nothing",
    );
}

#[test]
fn a_name_with_no_callees_ends_as_no_callees() {
    ends_as(
        "sym.callees name=nothing",
        &list("callees", "nothing"),
        "no callees of nothing yet (indexing)",
        "no callees of nothing",
    );
}

#[test]
fn a_name_with_no_references_ends_as_no_references() {
    ends_as(
        "sym.references name=nothing",
        &list("references", "nothing"),
        "no references to nothing yet (indexing)",
        "no references to nothing",
    );
}
