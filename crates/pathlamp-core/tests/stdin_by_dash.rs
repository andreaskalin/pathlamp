//! `search.filter_lines` and `bookmark.set` given `-`, standard input.
//! The session has a change poster, so it streams standard input and
//! reads none of it until `-` is opened. A terminal there is refused, so
//! the test that opens `-` runs in a child process with the null device.

use std::process::{Command, Stdio};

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

/// Runs the test `name` again in a process whose standard input is the
/// null device, whatever that of the test run is; `body` runs there.
fn with_null_stdin(name: &str, body: impl FnOnce()) {
    const CHILD: &str = "PATHLAMP_TEST_STDIN_CHILD";
    if std::env::var_os(CHILD).is_some() {
        return body();
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(report.contains("1 passed"), "{report}");
}

#[test]
fn filter_lines_of_open_dash_filters_its_document() {
    with_null_stdin(
        "filter_lines_of_open_dash_filters_its_document",
        filter_lines_of_open_dash,
    );
}

fn filter_lines_of_open_dash() {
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
