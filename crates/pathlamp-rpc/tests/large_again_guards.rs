//! What large-file-read-again (release 5) leaves as it was on a socket: a
//! `doc.reload` that no job is behind is answered at once, and an error as
//! it is. All of these passed before it.

mod large_file_socket;

use large_file_socket::*;
use serde_json::json;

/// Guard. The jobs would be held, so whatever is answered has waited for
/// none.
#[test]
fn a_reload_that_needs_no_job_is_answered_at_once() {
    let viewer = Viewer::new();
    let mut script = viewer.client();
    for (id, name, text, kind) in [
        (1, "small.csv", "a,b\n1,2\n".to_owned(), "table"),
        (2, "big.txt", plain(), "text"),
    ] {
        let path = viewer.project.file(name, &text);
        script.call(id, "doc.open", json!({ "path": path }));
        viewer.project.file(name, &format!("{text}3,4\n"));
        let reloaded = script.call(id + 10, "doc.reload", json!({ "path": path }));
        assert_whole(&reloaded, kind, 2);
        assert!(reloaded["stage"].is_string(), "{reloaded}");
        assert!(reloaded["line"].is_u64(), "{reloaded}");
    }
    assert_eq!(viewer.gate.arrived(), 0);
}

/// Guard.
#[test]
fn the_error_of_a_reload_is_answered_as_it_is() {
    let viewer = Viewer::new();
    let mut script = viewer.client();
    script.send(1, "doc.reload", json!({}));
    assert_eq!(script.answer(1)["error"]["code"], 1001);
    let missing = viewer.project.path("missing.csv");
    script.send(2, "doc.reload", json!({ "path": missing }));
    assert_eq!(script.answer(2)["error"]["code"], 1001);
    let small = viewer.project.path("other.md");
    script.call(3, "doc.open", json!({ "path": small }));
    std::fs::remove_file(&small).unwrap();
    script.send(4, "doc.reload", json!({}));
    assert_eq!(script.answer(4)["error"]["code"], 1001);
}
