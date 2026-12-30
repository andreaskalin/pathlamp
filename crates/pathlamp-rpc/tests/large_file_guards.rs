//! What large-file-answers-a-script (release 5) leaves as it was: a request
//! that no job is behind is answered at once, and an array of requests and
//! a question about a file that another has opened are answered for the text
//! there is, so that a script may wait by itself.

mod large_file_socket;

use large_file_socket::*;
use serde_json::{Value, json};

#[test]
fn an_array_of_requests_is_answered_at_once_with_the_job() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    let request = |id: u64, method: &str| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"path": path}});
    // The job is held: an answer that waited for it would not come.
    script.write(&json!([request(1, "doc.open"), request(2, "nav.goto")]));
    let answers: Value = serde_json::from_str(&script.line()).unwrap();
    assert_eq!(answers.as_array().unwrap().len(), 2, "{answers}");
    let opened = &answers[0]["result"];
    assert_reading(opened);
    assert_eq!(answers[1]["result"]["path"], path);
    // As the scripting guide says.
    script.send(3, "job.wait", json!({"job": opened["job"]}));
    viewer.gate.open();
    assert_eq!(script.result(3)["path"], path);
    let info = script.call(4, "doc.info", json!({ "path": path }));
    assert_whole(&as_opened(info), "table", 2);
}

#[test]
fn a_question_about_a_file_that_the_reader_opened_is_answered_at_once() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    viewer.reader_opens(&path);
    let mut script = viewer.client();
    let info = as_opened(script.call(1, "doc.info", json!({})));
    assert_reading(&info);
    assert_eq!(script.block_kinds(2), ["line"]);
    assert_eq!(script.call(3, "doc.outline", json!({}))["complete"], false);
    script.send(4, "job.wait", json!({"job": info["job"]}));
    viewer.gate.open();
    script.result(4);
    assert_eq!(script.block_kinds(5), ["table"]);
}

/// The jobs would be held, so whatever is answered has waited for none.
#[test]
fn a_file_that_needs_no_job_is_answered_at_once() {
    let viewer = Viewer::new();
    let text = viewer.project.file("big.txt", &plain());
    let small = viewer.project.path("other.md");
    let dir = viewer.project.dir.to_str().unwrap().to_owned();
    let mut script = viewer.client();
    for (id, path, kind) in [
        (1, &small, "markdown"),
        (2, &text, "text"),
        (3, &dir, "directory"),
    ] {
        let opened = script.call(id, "doc.open", json!({ "path": path }));
        assert_whole(&opened, kind, 1);
        let location = script.call(id + 10, "nav.goto", json!({ "path": path }));
        assert_eq!(location["path"], *path);
    }
    script.notify("doc.open", json!({ "path": small }));
    let info = script.call(20, "doc.info", json!({}));
    assert_eq!(info["path"], small);
}

#[test]
fn an_error_is_answered_as_it_is() {
    let viewer = Viewer::new();
    let missing = viewer.project.path("missing.csv");
    let big = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    for (id, method) in [(1, "doc.open"), (2, "nav.goto")] {
        script.send(id, method, json!({ "path": missing }));
        let answer = script.answer(id);
        assert_eq!(answer["error"]["code"], 1001, "{answer}");
    }
    script.send(3, "doc.open", json!({ "file": big }));
    assert_eq!(script.answer(3)["error"]["code"], -32602);
    // A place that the text does not have: nothing is opened.
    script.send(4, "nav.goto", json!({"path": big, "line": 1_000_000}));
    assert_eq!(script.answer(4)["error"]["code"], -32602);
    script.notify("doc.open", json!({ "path": missing }));
    script.write(&json!({"id": 5, "method": "doc.open", "params": {"path": big}}));
    assert_eq!(script.answer(5)["error"]["code"], -32600);
}

#[test]
fn a_server_without_events_waits_for_nothing() {
    let viewer = Viewer::without_events();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    assert_reading(&script.call(1, "doc.open", json!({ "path": path })));
}

/// A reload waits for the job that reads the file and for its own, and what
/// has been parsed is not awaited again.
#[test]
fn a_reload_is_answered_when_parsed_and_a_second_opening_at_once() {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    viewer.reader_opens(&path);
    let mut script = viewer.client();
    script.send(1, "doc.reload", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    assert!(!script.has_answer(), "the file is not parsed yet");
    viewer.gate.open();
    assert_whole(&script.result(1), "table", 3);
    let opened = script.call(2, "doc.open", json!({ "path": path }));
    assert_whole(&opened, "table", 3);
}
