//! What large-file-read-again (release 5) leaves as it was. All of these
//! passed before it: a session without a change poster, a file of the size or
//! less and one of plain text are reloaded at once. The jobs would be held,
//! so a revision that is there was parsed at once.

mod large_again_common;

use large_again_common::*;
use serde_json::json;

/// `name` with `old`, reloaded with `new`, answers with the new document.
#[track_caller]
fn at_once(mut reader: Reader, name: &str, old: &str, new: &str, kind: &str) {
    let project = Project::new();
    let path = project.file(name, old);
    reader.gate.open();
    reader.open(&path);
    reader.settle(READ);
    let (jobs, revision) = (reader.jobs(READ), reader.info(&path)["revision"].clone());
    reader.gate = Gate::default();
    project.file(name, new);
    reader.events("");
    let reloaded = reader.call("doc.reload", json!({ "path": path }));
    let next = revision.as_u64().unwrap() + 1;
    assert_whole(&reloaded, kind, next);
    assert!(reloaded["line"].is_u64(), "{reloaded}");
    assert!(reloaded["stage"].is_string(), "{reloaded}");
    assert_eq!(reader.events("doc.reloaded").len(), 1);
    assert!(text(&reader) == new);
    assert_eq!(reader.jobs(READ), jobs);
    assert_whole(&reader.info(&path), kind, next);
}

/// Guard: as `pathlamp run`, and one with a loop alone.
#[test]
fn a_session_without_a_change_poster_reloads_a_large_file_at_once() {
    for looped in [false, true] {
        for (name, old, kind) in [
            ("big.csv", csv(), "table"),
            ("big.md", markdown(), "markdown"),
            ("big.json", data(), "source"),
        ] {
            let mut reader = Reader::at_once();
            if looped {
                reader.session.set_job_waker(|| {});
            }
            at_once(reader, name, &old, &format!("{old}x\n"), kind);
        }
    }
}

/// Guard: up to the very size.
#[test]
fn a_file_of_the_size_or_less_is_reloaded_at_once() {
    let mut edge = csv();
    edge.truncate(LIMIT);
    at_once(Reader::held(), "edge.csv", "a,b\n1,2\n", &edge, "table");
    at_once(Reader::held(), "a.md", "# A\n", "# A\n\nmore\n", "markdown");
}

/// Guard: a large file that has become small.
#[test]
fn a_file_that_is_small_now_is_reloaded_at_once() {
    at_once(Reader::held(), "big.csv", &csv(), "a,b\n1,2\n", "table");
}

/// Guard: no parser is needed for it.
#[test]
fn a_large_plain_text_is_reloaded_at_once() {
    let new = format!("{}more\n", plain());
    at_once(Reader::held(), "big.txt", &plain(), &new, "text");
}

/// Guard: a small text, and one of plain text, that come while the file is
/// opened cancel the job of the opening, as they did.
#[test]
fn a_text_that_needs_no_job_ends_the_opening() {
    for (name, old, new, kind) in [
        ("big.csv", csv(), "a,b\n1,2\n".to_owned(), "table"),
        ("NOTES", markdown(), plain(), "text"),
    ] {
        let project = Project::new();
        let path = project.file(name, &old);
        let mut reader = Reader::held();
        assert_reading(&reader.open(&path));
        project.file(name, &new);
        let reloaded = reader.call("doc.reload", json!({}));
        assert_whole(&reloaded, kind, 2);
        assert_eq!(reader.states(READ), ["cancelled"]);
        reader.release();
        reader.turn_often();
        assert!(text(&reader) == new);
        assert_whole(&reader.info(&path), kind, 2);
    }
}
