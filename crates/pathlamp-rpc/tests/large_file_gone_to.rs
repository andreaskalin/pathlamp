//! `nav.goto` to a place in a large file is answered on a socket when the
//! file is parsed, with the place in it (release 5,
//! large-file-answers-a-script).

mod large_file_socket;

use large_file_socket::*;
use serde_json::{Value, json};

#[track_caller]
fn is_line_40_of(location: &Value, path: &str) {
    assert_eq!(location["path"], path, "{location}");
    assert_eq!(location["pos"]["line"], 40, "{location}");
}

#[test]
fn nav_goto_is_answered_with_the_place_when_the_file_is_parsed() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.send(1, "nav.goto", json!({"path": path, "line": 40}));
    viewer.until_it_waits(&mut script);
    assert!(!script.has_answer(), "the file is not parsed yet");
    let mut other = viewer.client();
    assert_eq!(other.call(2, "rpc.ping", json!({})), json!({}));
    viewer.gate.open();
    is_line_40_of(&script.result(1), &path);
    assert_eq!(script.block_kinds(2), ["table"]);
}

#[test]
fn nav_goto_in_a_file_that_is_still_read_waits_too() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    assert_reading(&viewer.reader_opens(&path));
    let mut script = viewer.client();
    script.send(1, "nav.goto", json!({"path": path, "line": 40}));
    viewer.until_it_waits(&mut script);
    assert!(!script.has_answer(), "the file is not parsed yet");
    viewer.gate.open();
    is_line_40_of(&script.result(1), &path);
    assert_eq!(script.block_kinds(2), ["table"]);
}

#[test]
fn after_a_notification_of_nav_goto_the_next_request_finds_the_parsed_document() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.notify("nav.goto", json!({"path": path, "line": 40}));
    script.send(1, "doc.info", json!({}));
    viewer.until_it_waits(&mut script);
    viewer.gate.open();
    assert_whole(&as_opened(script.result(1)), "table", 2);
}
