//! `doc.reload` through the dispatcher, on temporary files: the new
//! revision, the `doc.reloaded` event, the errors, and what a reload
//! leaves behind.

use std::fs;
use std::path::PathBuf;

use codeless_command::code;
use codeless_core::Session;
use serde_json::{Value, json};

fn scratch(name: &str) -> PathBuf {
    let dir = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-reload-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A session with `text` written to `name` in a directory of its own and
/// opened; the path is the one the document is keyed by.
fn opened(dir: &str, name: &str, text: &str) -> (Session, String) {
    let file = scratch(dir).join(name);
    fs::write(&file, text).unwrap();
    let path = file.to_str().unwrap().to_owned();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    (session, path)
}

fn revision(session: &mut Session, path: &str) -> u64 {
    call(session, "doc.info", json!({"path": path}))["revision"]
        .as_u64()
        .unwrap()
}

fn blocks_text(session: &mut Session, path: &str) -> String {
    call(session, "doc.blocks", json!({"path": path})).to_string()
}

#[test]
fn reload_of_a_changed_file_returns_its_info_with_the_revision_one_higher() {
    let (mut session, path) = opened("changed", "a.md", "# One\n\nfirst\n");
    let before = call(&mut session, "doc.info", json!({"path": path}));
    assert!(blocks_text(&mut session, &path).contains("first"));
    fs::write(&path, "# One\n\nsecond\n\nthird\n\nfourth\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(info["path"], path.as_str());
    assert_eq!(info["kind"], "markdown");
    assert_eq!(
        info["revision"].as_u64().unwrap(),
        before["revision"].as_u64().unwrap() + 1
    );
    assert_eq!(info["blocks"], 4, "{info}");
    assert_eq!(call(&mut session, "doc.info", json!({"path": path})), info);
    let blocks = blocks_text(&mut session, &path);
    assert!(blocks.contains("fourth"), "{blocks}");
    assert!(!blocks.contains("first"), "{blocks}");
}

#[test]
fn reload_without_a_path_reloads_the_current_document() {
    let (mut session, path) = opened("current", "a.md", "# One\n");
    let before = revision(&mut session, &path);
    fs::write(&path, "# One\n\nmore\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({}));
    assert_eq!(info["path"], path.as_str());
    assert_eq!(info["revision"].as_u64().unwrap(), before + 1);
    assert_eq!(info["blocks"], 2);
}

#[test]
fn reload_of_a_document_that_is_not_the_current_one_changes_only_that_document() {
    let (mut session, first) = opened("other", "a.md", "# A\n");
    let second = PathBuf::from(&first).with_file_name("b.md");
    fs::write(&second, "# B\n").unwrap();
    let second = second.to_str().unwrap().to_owned();
    call(&mut session, "doc.open", json!({"path": second}));
    let (a, b) = (
        revision(&mut session, &first),
        revision(&mut session, &second),
    );
    fs::write(&first, "# A\n\nchanged\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({"path": first}));
    assert_eq!(info["revision"].as_u64().unwrap(), a + 1);
    assert_eq!(revision(&mut session, &second), b);
    let current = call(&mut session, "session.info", json!({}));
    assert_eq!(current["current"], second.as_str(), "{current}");
}

#[test]
fn reload_of_a_path_that_is_not_open_is_1001_not_open() {
    let (mut session, _) = opened("notopen", "a.md", "# A\n");
    let stranger = scratch("notopen-other").join("b.md");
    fs::write(&stranger, "# B\n").unwrap();
    let error = session
        .dispatch("doc.reload", json!({"path": stranger}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "doc.not_open");
}

#[test]
fn reload_without_a_path_and_without_a_document_is_1001() {
    let error = Session::new()
        .dispatch("doc.reload", json!({}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "doc.no_current");
}

#[test]
fn reload_publishes_doc_reloaded_with_the_path_and_the_new_revision() {
    let (mut session, path) = opened("event", "a.md", "# A\n");
    let before = revision(&mut session, &path);
    let rx = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    fs::write(&path, "# A\n\nchanged\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({"path": path}));
    let event = rx.try_recv().expect("an event after the reload");
    assert_eq!(event.name, "doc.reloaded");
    assert_eq!(event.data, json!({"path": path, "revision": before + 1}));
    assert_eq!(event.data["revision"], info["revision"]);
    assert!(rx.try_recv().is_err(), "one event per reload");
}

#[test]
fn a_failed_reload_publishes_nothing() {
    let (mut session, path) = opened("noevent", "a.md", "# A\n");
    let rx = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    let error = session
        .dispatch("doc.reload", json!({"path": "/no/such/open/file.md"}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.not_open");
    fs::remove_file(&path).unwrap();
    let error = session
        .dispatch("doc.reload", json!({"path": path}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.not_found");
    assert!(rx.try_recv().is_err());
}

#[test]
fn reload_of_a_deleted_file_is_1001_not_found_and_leaves_the_document_as_it_was() {
    let (mut session, path) = opened("deleted", "a.md", "# A\n\nkept\n");
    let before = call(&mut session, "doc.info", json!({"path": path}));
    fs::remove_file(&path).unwrap();
    let error = session
        .dispatch("doc.reload", json!({"path": path}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "doc.not_found");
    assert_eq!(
        call(&mut session, "doc.info", json!({"path": path})),
        before
    );
    assert_eq!(
        call(&mut session, "session.info", json!({}))["current"],
        path.as_str()
    );
    assert!(blocks_text(&mut session, &path).contains("kept"));
    // Creating the file again reloads it.
    fs::write(&path, "# A\n\nback\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(
        info["revision"].as_u64().unwrap(),
        before["revision"].as_u64().unwrap() + 1
    );
    assert!(blocks_text(&mut session, &path).contains("back"));
}

#[test]
fn the_revision_strictly_increases_across_repeated_reloads() {
    let (mut session, path) = opened("repeat", "a.md", "# A\n");
    let mut last = revision(&mut session, &path);
    for n in 0..5 {
        fs::write(&path, format!("# A\n\nround {n}\n")).unwrap();
        let now = call(&mut session, "doc.reload", json!({"path": path}))["revision"]
            .as_u64()
            .unwrap();
        assert!(now > last, "{now} after {last}");
        assert_eq!(now, last + 1);
        last = now;
    }
    // A reload of an unchanged file is still a new revision.
    let same = call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(same["revision"].as_u64().unwrap(), last + 1);
}

#[test]
fn the_kind_is_detected_again_on_reload() {
    let (mut session, path) = opened("kind", "notes", "plain words, nothing more\n");
    let before = call(&mut session, "doc.info", json!({"path": path}));
    fs::write(&path, "# A heading\n\nand text\n\n## Another\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(
        info["revision"].as_u64().unwrap(),
        before["revision"].as_u64().unwrap() + 1
    );
    assert_eq!(info["kind"], "markdown", "was {before}");
}

#[test]
fn the_search_matches_of_the_old_revision_are_gone_after_a_reload() {
    let (mut session, path) = opened("search", "a.md", "# A\n\nneedle one\n\nneedle two\n");
    call(&mut session, "search.start", json!({"pattern": "needle"}));
    call(&mut session, "search.accept", json!({}));
    let count = |session: &mut Session| {
        call(session, "search.matches", json!({}))["matches"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(count(&mut session), 2);
    fs::write(&path, "# A\n\nneedle one\n\nneedle two\n\nneedle three\n").unwrap();
    call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(count(&mut session), 0, "matches belong to their revision");
}

#[test]
fn reload_of_standard_input_is_1003_not_a_file() {
    let error = Session::new()
        .dispatch("doc.reload", json!({"path": "-"}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "doc.not_a_file");
}

#[test]
fn reload_of_a_directory_document_is_1003_not_a_file() {
    let dir = scratch("dir");
    let mut session = Session::new();
    let info = call(&mut session, "doc.open", json!({"path": dir}));
    assert_eq!(info["kind"], "directory");
    let before = info["revision"].as_u64().unwrap();
    for params in [json!({}), json!({"path": info["path"]})] {
        let error = session.dispatch("doc.reload", params).unwrap_err();
        assert_eq!(error.code(), code::NOT_PERMITTED);
        assert_eq!(error.kind(), "doc.not_a_file");
    }
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["revision"],
        before
    );
}

#[test]
fn reload_of_a_help_document_is_1003_not_a_file() {
    let mut session = Session::new();
    let info = call(&mut session, "help.open", json!({}));
    assert_eq!(info["kind"], "help");
    let error = session
        .dispatch("doc.reload", json!({"path": info["path"]}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "doc.not_a_file");
}

#[test]
fn reload_of_a_results_document_is_1003_not_a_file() {
    let (mut session, path) = opened("results", "a.md", "# A\n\nneedle\n");
    let result = call(
        &mut session,
        "search.filter_lines",
        json!({"path": path, "pattern": "needle"}),
    );
    assert_eq!(result["document"]["kind"], "results");
    let error = session.dispatch("doc.reload", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "doc.not_a_file");
}

#[test]
fn the_current_document_keeps_its_line_across_a_reload_and_the_last_line_when_shorter() {
    let long: String = (1..=40).map(|n| format!("line {n}\n\n")).collect();
    let (mut session, path) = opened("line", "a.md", &long);
    call(
        &mut session,
        "nav.update",
        json!({"line": 20, "top_line": 15}),
    );
    let line = |session: &mut Session| {
        call(session, "session.info", json!({}))["location"]["pos"]["line"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(line(&mut session), 20);
    call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(line(&mut session), 20, "the same line number");
    fs::write(&path, "short").unwrap();
    call(&mut session, "doc.reload", json!({"path": path}));
    assert_eq!(line(&mut session), 1, "the last line of a one-line file");
}

#[test]
fn doc_reload_is_registered_as_a_session_command() {
    let session = Session::new();
    let info = session
        .registry()
        .command("doc.reload")
        .expect("doc.reload is registered");
    assert_eq!(info.layer(), codeless_command::Layer::Session);
}
