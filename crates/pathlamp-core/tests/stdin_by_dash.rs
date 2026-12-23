//! `search.filter_lines` and `bookmark.set` given `-`, standard input.
//! The session has a change poster, so it streams standard input and
//! reads none of it until `-` is opened.

use pathlamp_core::Session;
use serde_json::json;

fn streaming() -> Session {
    let mut session = Session::new();
    session.set_change_poster(|_| {});
    session
}

#[test]
fn filter_lines_of_dash_that_is_not_open_is_not_open() {
    let error = streaming()
        .dispatch("search.filter_lines", json!({"path": "-", "pattern": "a"}))
        .expect_err("`-` is not open");

    assert_eq!(error.kind(), "doc.not_open", "{error:?}");
}

#[test]
fn filter_lines_of_open_dash_filters_its_document() {
    let mut session = streaming();
    session.dispatch("doc.open", json!({"path": "-"})).unwrap();

    let filtered = session
        .dispatch("search.filter_lines", json!({"path": "-", "pattern": "a"}))
        .unwrap();

    assert_eq!(filtered["document"]["path"], "results:filter_lines:-");
}

#[test]
fn bookmark_set_of_dash_is_not_a_file() {
    let error = streaming()
        .dispatch("bookmark.set", json!({"name": "in", "path": "-"}))
        .expect_err("standard input cannot be opened again later");

    assert_eq!(error.kind(), "doc.not_a_file", "{error:?}");
}
