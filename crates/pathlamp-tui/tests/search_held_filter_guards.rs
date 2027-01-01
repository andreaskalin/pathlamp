//! What `search.filter_lines` does as before (filter-beside-the-loop,
//! release 5): a file that is not open is read and answered, and a request
//! is answered at once whatever the reader searches for. Each wait has a
//! deadline that fails.

mod search_held_common;

use std::time::Instant;

use search_held_common::*;
use serde_json::{Value, json};

/// Another file beside that of `view`, which is not open.
fn other(view: &Viewer) -> String {
    let path = view.path.replace("doc.txt", "other.txt");
    std::fs::write(&path, "one beta\ntwo\nthree beta\n").unwrap();
    path
}

/// Turns until the list of the other file is shown.
fn wait_for_its_list(view: &mut Viewer) {
    let started = Instant::now();
    while !(view.shows("one beta") && view.shows("three beta")) {
        assert!(started.elapsed() < DEADLINE, "{:#?}", view.screen());
        view.pump();
        std::thread::yield_now();
    }
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
}

/// It is read again each time the command runs: a command that was put back
/// for it would be so for ever.
#[test]
fn a_file_that_is_not_open_is_answered_to_a_key() {
    let mut view = Viewer::held(TEXT);
    let command = format!("search.filter_lines pattern=beta path={}", other(&view));
    let params = json!({ "keys": "Q", "command": command, "context": "document" });
    view.run("keys.bind", params);
    // No worker is waited for.
    view.settle();
    view.close();
    view.key("Q");
    wait_for_its_list(&mut view);
}

#[test]
fn a_file_that_is_not_open_is_answered_to_a_request() {
    let mut view = Viewer::held(TEXT);
    let path = other(&view);
    let found = view.run(
        "search.filter_lines",
        json!({ "pattern": "beta", "path": path }),
    );
    assert_eq!(found["document"]["kind"], "results", "{found}");
    wait_for_its_list(&mut view);
}

/// The pattern being typed may take hours: a request that needs nothing of
/// it does not wait for it, and the search of it goes on.
#[test]
fn a_request_does_not_wait_for_the_pattern_being_typed() {
    let ask = |view: &mut Viewer| -> Value {
        let path = view.path.clone();
        view.run(
            "search.filter_lines",
            json!({ "pattern": "beta", "path": path }),
        )
    };
    let mut twin = Viewer::instant(TEXT);
    twin.key("/");
    twin.type_keys("al");
    ask(&mut twin);
    let wanted = twin.seen();

    let mut view = Viewer::held(TEXT);
    view.key("/");
    view.settle();
    let held = view.gate().arrived();
    view.close();
    view.type_keys("al");
    view.gate().wait_arrived(held + 1);
    ask(&mut view);
    assert_eq!(view.seen().rows, wanted.rows, "with the search still held");
    view.release();
    assert_eq!(view.seen().rows, wanted.rows);
}
