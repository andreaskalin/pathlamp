//! A results list replaced while it is shown: the place left in the old
//! list is not a place in the new, shorter one.

mod places_support;

use pathlamp_core::Session;
use places_support::{assert_all_within, call, current, entries};
use serde_json::{Value, json};

struct Replaced {
    _dir: tempfile::TempDir,
    session: Session,
    list: String,
}

/// A file of sixty lines filtered to all of them, the list left at line
/// 50, and then replaced by the one line matching `row 7`.
fn replaced_list() -> Replaced {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-replaced-results-")
        .tempdir()
        .unwrap();
    let file = std::fs::canonicalize(dir.path()).unwrap().join("f.txt");
    let text: String = (1..=60).map(|l| format!("row {l}\n")).collect();
    std::fs::write(&file, text).unwrap();
    let file = file.to_string_lossy().into_owned();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": file }));
    let filter = |session: &mut Session, pattern: &str| -> Value {
        let params = json!({"path": file, "pattern": pattern});
        call(session, "search.filter_lines", params)["document"]["path"].clone()
    };
    let list = filter(&mut session, "row");
    // The cursor taken to line 50, as a client reports it (`nav.goto`
    // takes no results list).
    let at = json!({"line": 50, "top_line": 40});
    call(&mut session, "nav.update", at);
    assert_eq!(current(&mut session)["pos"]["line"], 50);
    assert_eq!(
        filter(&mut session, "row 7"),
        list,
        "the same list, replaced"
    );
    Replaced {
        _dir: dir,
        session,
        list: list.as_str().unwrap().to_owned(),
    }
}

#[test]
fn back_to_a_replaced_results_list_goes_to_a_place_within_it() {
    let mut replaced = replaced_list();

    let reached = call(&mut replaced.session, "nav.back", json!({}));

    assert_eq!(reached["path"], replaced.list.as_str(), "{reached}");
    assert_eq!(
        reached["pos"]["line"], 1,
        "of a list of one line: {reached}"
    );
    assert_all_within(&mut replaced.session);
}

#[test]
fn jumping_to_an_entry_of_a_replaced_results_list_goes_to_a_place_within_it() {
    let mut replaced = replaced_list();
    let listed = entries(&mut replaced.session);
    // The newest entry but the one of the new list: the place left.
    let index = listed.len() - 2;
    assert_eq!(listed[index]["path"], replaced.list.as_str(), "{listed:?}");

    let reached = call(&mut replaced.session, "nav.jump", json!({ "index": index }));

    assert_eq!(
        reached["pos"]["line"], 1,
        "of a list of one line: {reached}"
    );
    assert_all_within(&mut replaced.session);
}

/// Without going anywhere: what `nav.history` lists is in the new list.
#[test]
fn the_history_lists_no_place_past_the_end_of_a_replaced_results_list() {
    let mut replaced = replaced_list();

    assert_all_within(&mut replaced.session);
}
