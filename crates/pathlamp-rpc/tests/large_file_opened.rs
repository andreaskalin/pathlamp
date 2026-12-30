//! `doc.open` of a large file on a socket is answered when the file is
//! parsed, and everything asked after it on that connection is about the
//! parsed document; the loop, the keys and the other connections go on
//! meanwhile (release 5, large-file-answers-a-script).

mod large_file_socket;

use large_file_socket::*;
use serde_json::json;

#[test]
fn doc_open_is_answered_with_the_parsed_document() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    viewer.gate.open();
    let opened = script.result(1);
    assert_whole(&opened, "table", 2);
    assert_eq!(opened["path"], path);
    assert_eq!(script.block_kinds(2), ["table"]);
    let info = script.call(3, "doc.info", json!({}));
    assert_eq!(opened, as_opened(info), "the same as doc.info says");
}

#[test]
fn what_is_sent_right_after_doc_open_is_about_the_parsed_document() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.md", &markdown());
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    script.send(2, "doc.blocks", json!({}));
    script.send(3, "doc.outline", json!({}));
    viewer.gate.wait_arrived(1);
    viewer.gate.open();
    assert_whole(&script.result(1), "markdown", 2);
    let kinds = kinds(&script.result(2));
    assert!(kinds.contains(&"heading".to_owned()), "{kinds:?}");
    let outline = script.result(3);
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"][0]["text"], "Part 0");
}

#[test]
fn the_keys_and_other_connections_are_served_while_it_waits() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    let mut other = viewer.client();
    assert_eq!(other.call(2, "rpc.ping", json!({})), json!({}));
    let session = other.call(3, "session.info", json!({}));
    assert_reading(&session["documents"][0]);
    viewer.types("left");
    let ran = viewer
        .ran
        .recv_timeout(WATCHDOG)
        .expect("the key's command");
    assert!(ran.starts_with("nav.back"), "{ran}");
    let small = viewer.project.path("other.md");
    assert_whole(
        &other.call(4, "doc.open", json!({ "path": small })),
        "markdown",
        1,
    );
    assert!(!script.has_answer(), "the file is not parsed yet");
    viewer.gate.open();
    let opened = script.result(1);
    assert_whole(&opened, "table", 2);
    assert_eq!(opened["path"], path, "not of the current document");
}

#[test]
fn a_file_that_the_reader_has_opened_and_that_is_still_read_is_waited_for() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    assert_reading(&viewer.reader_opens(&path));
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    viewer.gate.open();
    assert_whole(&script.result(1), "table", 2);
    assert_eq!(script.block_kinds(2), ["table"]);
}

#[test]
fn two_connections_that_open_the_same_file_both_get_the_parsed_document() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut first = viewer.client();
    let mut second = viewer.client();
    first.send(1, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    second.send(2, "doc.open", json!({ "path": path }));
    viewer.until_it_waits(&mut second);
    viewer.gate.open();
    assert_whole(&first.result(1), "table", 2);
    assert_whole(&second.result(2), "table", 2);
    let jobs = first.call(3, "job.list", json!({}));
    let jobs = jobs["jobs"].as_array().unwrap().iter();
    assert_eq!(jobs.filter(|job| job["command"] == "doc.read").count(), 1);
}

#[test]
fn after_a_notification_the_next_request_finds_the_parsed_document() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.notify("doc.open", json!({ "path": path }));
    script.send(1, "doc.info", json!({}));
    viewer.gate.wait_arrived(1);
    viewer.gate.open();
    // Its first line is that of the request: the notification has none.
    assert_whole(&as_opened(script.result(1)), "table", 2);
}

/// A line of JSON is safe to print, whatever the name of the file holds.
#[test]
fn a_character_that_turns_the_text_around_is_escaped_in_the_answer() {
    let viewer = Viewer::new();
    let name = "big\u{202e}\u{7f}å.csv";
    let path = viewer.project.file(name, &csv());
    let mut script = viewer.client();
    script.write(&json!({
        "jsonrpc": "2.0", "id": "\u{202e}1", "method": "doc.open", "params": {"path": path},
    }));
    viewer.gate.wait_arrived(1);
    viewer.gate.open();
    let line = script.line();
    let answer: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(answer["id"], "\u{202e}1");
    assert_whole(&answer["result"], "table", 2);
    assert_eq!(answer["result"]["path"], path);
    assert!(!line.contains(['\u{202e}', '\u{7f}']), "{line:?}");
}

/// What a terminal only shows stays as it is, as in the loop's own answers.
#[test]
fn a_harmless_character_is_not_escaped_in_the_answer() {
    let viewer = Viewer::new();
    let path = viewer.project.file("bigé.csv", &csv());
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    viewer.gate.open();
    let line = script.line();
    let answer: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_whole(&answer["result"], "table", 2);
    assert_eq!(answer["result"]["path"], path);
    assert!(line.contains("bigé.csv"), "{line:?}");
}
