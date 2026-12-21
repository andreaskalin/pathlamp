//! `doc.reload` through the dispatcher, on temporary files: the new
//! revision, the `doc.reloaded` event, the errors, and what a reload
//! leaves behind.

use std::fs;
use std::path::PathBuf;

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-reload-{name}-"))
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    (temp, dir)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A session with `text` written to `name` in a directory of its own and
/// opened; the path is the one the document is keyed by.
fn opened(dir: &str, name: &str, text: &str) -> (tempfile::TempDir, Session, String) {
    let (temp, dir) = scratch(dir);
    let file = dir.join(name);
    fs::write(&file, text).unwrap();
    let path = file.to_str().unwrap().to_owned();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    (temp, session, path)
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
    let (_dir, mut session, path) = opened("changed", "a.md", "# One\n\nfirst\n");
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
    assert_eq!(info["stage"], "text", "{info}");
    let mut plain = info.clone();
    plain.as_object_mut().unwrap().remove("stage");
    plain.as_object_mut().unwrap().remove("line");
    assert_eq!(call(&mut session, "doc.info", json!({"path": path})), plain);
    let blocks = blocks_text(&mut session, &path);
    assert!(blocks.contains("fourth"), "{blocks}");
    assert!(!blocks.contains("first"), "{blocks}");
}

#[test]
fn reload_without_a_path_reloads_the_current_document() {
    let (_dir, mut session, path) = opened("current", "a.md", "# One\n");
    let before = revision(&mut session, &path);
    fs::write(&path, "# One\n\nmore\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({}));
    assert_eq!(info["path"], path.as_str());
    assert_eq!(info["revision"].as_u64().unwrap(), before + 1);
    assert_eq!(info["blocks"], 2);
}

#[test]
fn reload_of_a_document_that_is_not_the_current_one_changes_only_that_document() {
    let (_dir, mut session, first) = opened("other", "a.md", "# A\n");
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
    let (_dir, mut session, _) = opened("notopen", "a.md", "# A\n");
    let (_other, other) = scratch("notopen-other");
    let stranger = other.join("b.md");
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
    let (_dir, mut session, path) = opened("event", "a.md", "# A\n");
    let before = revision(&mut session, &path);
    let rx = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    fs::write(&path, "# A\n\nchanged\n").unwrap();
    let info = call(&mut session, "doc.reload", json!({"path": path}));
    let event = rx.try_recv().expect("an event after the reload");
    assert_eq!(event.name, "doc.reloaded");
    assert_eq!(event.data["path"], path.as_str());
    assert_eq!(event.data["revision"], before + 1);
    assert_eq!(event.data["revision"], info["revision"]);
    assert!(rx.try_recv().is_err(), "one event per reload");
}

#[test]
fn a_failed_reload_publishes_nothing() {
    let (_dir, mut session, path) = opened("noevent", "a.md", "# A\n");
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
    let (_dir, mut session, path) = opened("deleted", "a.md", "# A\n\nkept\n");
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
    let (_dir, mut session, path) = opened("repeat", "a.md", "# A\n");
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
    let (_dir, mut session, path) = opened("kind", "notes", "plain words, nothing more\n");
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
    let (_dir, mut session, path) = opened("search", "a.md", "# A\n\nneedle one\n\nneedle two\n");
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
    let (_dir, dir) = scratch("dir");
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
    let (_dir, mut session, path) = opened("results", "a.md", "# A\n\nneedle\n");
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
    let (_dir, mut session, path) = opened("line", "a.md", &long);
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
    assert_eq!(info.layer(), pathlamp_command::Layer::Session);
}

// Keeping the place: re-anchoring after a reload.

/// A markdown file of twelve parts: part `n` is a heading on line
/// `4n - 1` and a paragraph of its own on line `4n + 1`.
fn parts() -> String {
    let parts: String = (1..=12)
        .map(|n| format!("## Part {n}\n\nparagraph number {n} of the file\n\n"))
        .collect();
    format!("# Top\n\n{parts}")
}

fn line_of(location: &Value) -> u64 {
    location["pos"]["line"].as_u64().unwrap()
}

fn text_at(text: &str, location: &Value) -> String {
    text.lines()
        .nth(line_of(location) as usize - 1)
        .unwrap()
        .to_owned()
}

#[test]
fn lines_inserted_above_keep_the_location_history_and_marks_on_the_same_text() {
    let (_dir, mut session, a) = opened("anchor", "a.md", &parts());
    let b = PathBuf::from(&a).with_file_name("b.md");
    fs::write(&b, "# B\n\nother\n").unwrap();
    let b = b.to_str().unwrap().to_owned();
    call(&mut session, "doc.open", json!({"path": b}));
    call(&mut session, "nav.goto", json!({"path": a, "line": 13}));
    call(&mut session, "nav.goto", json!({"path": a, "line": 21}));
    call(
        &mut session,
        "nav.update",
        json!({"line": 21, "col": 5, "top_line": 15}),
    );
    call(&mut session, "mark.set", json!({"name": "a"}));
    call(
        &mut session,
        "mark.set",
        json!({"name": "B", "path": b, "line": 3}),
    );
    let history =
        |session: &mut Session| call(session, "nav.history", json!({}))["entries"].clone();
    let mark = |session: &mut Session, name: &str| call(session, "mark.get", json!({"name": name}));
    let before = history(&mut session);
    assert_eq!(before.as_array().unwrap().len(), 4, "{before}");
    let old = parts();
    let current = call(&mut session, "session.info", json!({}))["location"].clone();
    let (mark_a, previous, global) = (
        mark(&mut session, "a"),
        mark(&mut session, "'"),
        mark(&mut session, "B"),
    );
    assert_eq!(text_at(&old, &current), "paragraph number 5 of the file");
    assert_eq!(text_at(&old, &previous), "paragraph number 3 of the file");

    let new = format!("inserted one\ninserted two\ninserted three\n{old}");
    fs::write(&a, &new).unwrap();
    call(&mut session, "doc.reload", json!({"path": a}));

    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(location["path"], a.as_str());
    assert_eq!(line_of(&location), 24, "{location}");
    assert_eq!(location["pos"]["col"], 5);
    assert_eq!(text_at(&new, &location), text_at(&old, &current));
    assert_eq!(location["view"]["top_line"], 18, "{location}");
    assert_eq!(location["view"]["hscroll"], current["view"]["hscroll"]);

    let after = history(&mut session);
    assert_eq!(after[1], before[1], "the entry of the other document");
    for i in [0, 2, 3] {
        let (was, is) = (&before[i]["location"], &after[i]["location"]);
        assert_eq!(is["path"], a.as_str());
        assert_eq!(line_of(is), line_of(was) + 3, "entry {i}: {after}");
        assert_eq!(text_at(&new, is), text_at(&old, was));
    }

    let now_a = mark(&mut session, "a");
    assert_eq!(line_of(&now_a), line_of(&mark_a) + 3);
    assert_eq!(now_a["pos"]["col"], 5);
    let now_previous = mark(&mut session, "'");
    assert_eq!(line_of(&now_previous), line_of(&previous) + 3);
    assert_eq!(text_at(&new, &now_previous), text_at(&old, &previous));
    assert_eq!(
        mark(&mut session, "B"),
        global,
        "a mark in another document"
    );
}

#[test]
fn deleted_text_under_a_surviving_heading_lands_on_the_heading_after_a_reload() {
    let old = parts();
    let (_dir, mut session, a) = opened("heading", "a.md", &old);
    call(&mut session, "nav.update", json!({"line": 13}));
    let new = format!(
        "inserted\n{}",
        old.replace("paragraph number 3 of the file", "rewritten")
    );
    fs::write(&a, &new).unwrap();
    call(&mut session, "doc.reload", json!({"path": a}));
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(text_at(&new, &location), "## Part 3", "{location}");
    assert_eq!(location["anchor"]["heading_slug"], "part-3", "{location}");
}

#[test]
fn a_source_document_keeps_its_place_by_snippet_after_a_reload() {
    let old = "fn one() {\n    let a = 1;\n}\n\nfn two() {\n    let b = 2;\n}\n";
    let (_dir, mut session, path) = opened("source", "a.rs", old);
    assert_eq!(
        call(&mut session, "doc.info", json!({"path": path}))["kind"],
        "source"
    );
    call(&mut session, "nav.update", json!({"line": 6, "col": 9}));
    let new = format!("// header\n// more\n{old}");
    fs::write(&path, &new).unwrap();
    call(&mut session, "doc.reload", json!({"path": path}));
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(line_of(&location), 8, "{location}");
    assert_eq!(location["pos"]["col"], 9);
}

#[test]
fn a_highlighted_source_document_s_anchor_names_its_definition_after_a_reload() {
    let old = "fn one() {\n    let a = 1;\n}\n\nfn two() {\n    let b = 2;\n}\n";
    let (_dir, mut session, path) = opened("source-definition", "a.rs", old);
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    call(&mut session, "nav.update", json!({"line": 6}));
    fs::write(&path, old.replace("let b = 2;", "let c = 3;")).unwrap();
    call(&mut session, "doc.reload", json!({"path": path}));
    let location = call(&mut session, "session.info", json!({}))["location"].clone();
    assert_eq!(line_of(&location), 6, "by its line: {location}");
    assert_eq!(location["anchor"]["heading_slug"], "two", "{location}");
}

// A search in progress across a reload.

/// 200 lines `row n`; line 50 holds `needle`. With `above`, that many
/// lines come before the first.
fn rows(above: usize, needle: bool) -> String {
    let mut text: String = (1..=above).map(|n| format!("inserted {n}\n")).collect();
    for n in 1..=200 {
        match n {
            50 if needle => text.push_str("the needle row 50\n"),
            _ => text.push_str(&format!("row {n}\n")),
        }
    }
    text
}

/// A session on `rows(0, true)` with a search for `needle` started at
/// line 40, top line 30.
fn searching(dir: &str) -> (tempfile::TempDir, Session, String) {
    let (temp, mut session, path) = opened(dir, "rows.txt", &rows(0, true));
    call(&mut session, "nav.goto", json!({"path": path, "line": 40}));
    call(
        &mut session,
        "nav.update",
        json!({"line": 40, "col": 1, "top_line": 30}),
    );
    let found = call(&mut session, "search.start", json!({"pattern": "needle"}));
    assert_eq!(line_of(&found["location"]), 50);
    (temp, session, path)
}

fn reload_with(session: &mut Session, path: &str, text: &str) {
    fs::write(path, text).unwrap();
    call(session, "doc.reload", json!({"path": path}));
}

#[test]
fn search_abort_after_a_reload_returns_to_the_text_of_the_old_start() {
    let (_dir, mut session, path) = searching("live-abort");
    reload_with(&mut session, &path, &rows(20, true));
    let location = call(&mut session, "search.abort", json!({}));
    assert_eq!(line_of(&location), 60, "{location}");
    assert_eq!(location["pos"]["col"], 1);
    assert_eq!(location["view"]["top_line"], 50, "{location}");
    assert_eq!(text_at(&rows(20, true), &location), "row 40");
}

#[test]
fn the_start_of_a_search_in_progress_is_found_again_by_a_reload() {
    let (_dir, mut session, path) = searching("live-start");
    let line = |session: &Session| session.search_start().map(|start| start.pos.line);
    let began = line(&session).unwrap();
    reload_with(&mut session, &path, &rows(20, true));
    assert_eq!(line(&session), Some(began + 20));
    call(&mut session, "search.abort", json!({}));
    assert_eq!(line(&session), None);
}

/// The location a client shows while the pattern is typed, after a reload
/// that adds a nearer match, one that takes all away, and in another
/// document.
#[test]
fn the_location_goes_to_where_a_search_in_progress_is_in_the_new_text() {
    let (_dir, mut session, path) = searching("live-show");
    let shown = |session: &mut Session| {
        let moved = session.moved_generation();
        let found = session.search_location();
        session.show_search();
        let location = session.current_location().unwrap().clone();
        if session.moved_generation() > moved {
            assert_eq!(found.as_ref(), Some(&location));
        }
        (location, session.moved_generation() > moved)
    };
    let nearer = rows(0, true).replace("row 45\n", "needle 45\n");
    reload_with(&mut session, &path, &nearer);
    let (location, moved) = shown(&mut session);
    assert_eq!((location.pos.line, location.view, moved), (45, None, true));
    reload_with(&mut session, &path, &rows(20, false));
    let (location, moved) = shown(&mut session);
    let top = location.view.map(|view| view.top_line);
    assert_eq!((location.pos.line, top, moved), (60, Some(50), true));
    let other = PathBuf::from(&path).with_file_name("other.txt");
    fs::write(&other, "one\ntwo\n").unwrap();
    call(&mut session, "doc.open", json!({"path": other}));
    assert!(!shown(&mut session).1, "another document is current");
    call(&mut session, "nav.goto", json!({"path": path, "line": 3}));
    call(&mut session, "search.abort", json!({}));
    let (location, moved) = shown(&mut session);
    assert_eq!((location.pos.line, moved), (60, false), "no search");
}

/// A place that another command gave the session since the search last
/// moved it is not the search's, also when a match is found nearer by.
#[test]
fn a_location_given_by_another_command_is_not_moved_to_the_search_in_progress() {
    for (method, line) in [("nav.goto", 60), ("search.next", 90), ("doc.open", 1)] {
        let two = rows(0, true).replace("row 90\n", "needle 90\n");
        let (_dir, mut session, path) = searching("live-elsewhere");
        reload_with(&mut session, &path, &two);
        let params = match method {
            "nav.goto" => json!({"path": path, "line": line}),
            "search.next" => json!({}),
            _ => json!({"path": path}),
        };
        call(&mut session, method, params);
        reload_with(&mut session, &path, &two.replace("row 45\n", "needle 45\n"));
        assert_eq!(session.search_location(), None, "{method}");
        session.show_search();
        let at = session.current_location().unwrap().pos.line;
        assert_eq!(at, line, "{method}");
        call(&mut session, "search.update", json!({"pattern": "needle"}));
        let at = session.search_location().map(|at| at.pos.line);
        assert_eq!(at, Some(45), "the search moved it again");
    }
}

#[test]
fn search_accept_after_a_reload_jumps_to_the_match_in_the_new_text() {
    let (_dir, mut session, path) = searching("live-accept");
    reload_with(&mut session, &path, &rows(20, true));
    let location = call(&mut session, "search.accept", json!({}));
    assert_eq!(line_of(&location), 70, "{location}");
    assert_eq!(text_at(&rows(20, true), &location), "the needle row 50");
    let entries = call(&mut session, "nav.history", json!({}))["entries"].clone();
    let lines: Vec<u64> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| line_of(&e["location"]))
        .collect();
    assert_eq!(lines.last(), Some(&70), "{entries}");
    assert_eq!(
        lines[lines.len() - 2],
        60,
        "the entry below is the re-anchored start: {entries}"
    );
}

#[test]
fn the_matches_after_a_reload_are_in_the_new_text_and_search_next_steps_through_them() {
    let (_dir, mut session, path) = searching("live-matches");
    let new = format!("{}needle again\n", rows(20, true));
    reload_with(&mut session, &path, &new);
    let matches = call(&mut session, "search.matches", json!({}))["matches"].clone();
    let matches = matches.as_array().unwrap();
    assert_eq!(matches.len(), 2, "{matches:?}");
    for m in matches {
        let (start, end) = (
            m["range"]["start"]["offset"].as_u64().unwrap() as usize,
            m["range"]["end"]["offset"].as_u64().unwrap() as usize,
        );
        assert_eq!(&new[start..end], "needle");
    }
    let next = call(&mut session, "search.next", json!({}));
    assert_eq!(line_of(&next), 221, "{next}");
    assert_eq!(next["wrapped"], false);
}

#[test]
fn a_pattern_the_new_text_no_longer_holds_leaves_no_current_match() {
    let (_dir, mut session, path) = searching("live-gone");
    reload_with(&mut session, &path, &rows(20, false));
    let matches = call(&mut session, "search.matches", json!({}))["matches"].clone();
    assert!(matches.as_array().unwrap().is_empty(), "{matches}");
    let error = session.dispatch("search.accept", json!({})).unwrap_err();
    assert_eq!(error.kind(), "search.no_match");
    let location = call(&mut session, "search.abort", json!({}));
    assert_eq!(line_of(&location), 60, "the search was still in progress");
}

#[test]
fn a_search_in_another_document_is_left_alone_by_a_reload() {
    let (_dir, mut session, path) = searching("live-other");
    let other = PathBuf::from(&path).with_file_name("other.txt");
    fs::write(&other, "one\ntwo\n").unwrap();
    let other = other.to_str().unwrap().to_owned();
    call(&mut session, "doc.open", json!({"path": other}));
    fs::write(&other, "zero\none\ntwo\n").unwrap();
    call(&mut session, "doc.reload", json!({"path": other}));
    call(&mut session, "nav.goto", json!({"path": path, "line": 50}));
    let location = call(&mut session, "search.abort", json!({}));
    assert_eq!(location["path"], path.as_str());
    assert_eq!(line_of(&location), 40, "the start, not re-anchored");
}

mod live_search_props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// Lines of 20 to 30 bytes from `abcd `; the start line is at
        /// least four lines (80 bytes) from either end, so the edit,
        /// lines of `zzz` at both ends, leaves its line and 64 bytes of
        /// context alone.
        #[test]
        fn the_start_is_on_the_same_text_and_every_match_is_an_occurrence(
            lines in prop::collection::vec("[abcd ]{20,30}", 12..24),
            start_line in 4usize..8,
            from in 0usize..10,
            len in 1usize..6,
            above in 1usize..9,
            below in 0usize..5,
        ) {
            let start_line = start_line.min(lines.len() - 5);
            let source = &lines[start_line + 1];
            let from = from.min(source.len() - 1);
            let pattern: String = source.chars().skip(from).take(len).collect();
            prop_assume!(!pattern.trim().is_empty());
            let old: String = lines.iter().map(|l| format!("{l}\n")).collect();
            let (_dir, mut session, path) = opened("live-prop", "p.txt", &old);
            call(&mut session, "nav.goto", json!({"path": path, "line": start_line + 1}));
            call(&mut session, "search.start", json!({"pattern": pattern, "mode": "plain", "case": "sensitive"}));
            let mut new: String = (0..above).map(|n| format!("zzz {n}\n")).collect();
            new.push_str(&old);
            new.extend((0..below).map(|n| format!("zzz end {n}\n")));
            reload_with(&mut session, &path, &new);
            for m in call(&mut session, "search.matches", json!({}))["matches"].as_array().unwrap() {
                let start = m["range"]["start"]["offset"].as_u64().unwrap() as usize;
                let end = m["range"]["end"]["offset"].as_u64().unwrap() as usize;
                prop_assert_eq!(&new[start..end], pattern.as_str());
            }
            let location = call(&mut session, "search.abort", json!({}));
            prop_assert_eq!(text_at(&new, &location), lines[start_line].clone());
        }
    }
}

// The stage that found the current location again (P61).

/// Reloads `path` after writing `text`; the result and the event's data.
fn reload_stage(session: &mut Session, path: &str, text: &str) -> (Value, Value) {
    let rx = session
        .registry()
        .bus()
        .subscribe_in_process("doc.reloaded");
    fs::write(path, text).unwrap();
    let result = call(session, "doc.reload", json!({"path": path}));
    let event = rx.try_recv().expect("an event after the reload");
    (result, event.data)
}

#[test]
fn the_stage_is_exact_for_an_unchanged_file() {
    let (_dir, mut session, path) = opened("stage-exact", "a.md", &parts());
    call(&mut session, "nav.update", json!({"line": 13}));
    let (result, data) = reload_stage(&mut session, &path, &parts());
    assert_eq!(result["stage"], "exact", "{result}");
    assert_eq!(data["stage"], "exact", "{data}");
}

#[test]
fn the_stage_is_text_for_lines_inserted_above() {
    let (_dir, mut session, path) = opened("stage-text", "a.md", &parts());
    call(&mut session, "nav.update", json!({"line": 13}));
    let new = format!("inserted\n{}", parts());
    let (result, data) = reload_stage(&mut session, &path, &new);
    assert_eq!(result["stage"], "text", "{result}");
    assert_eq!(data["stage"], "text", "{data}");
}

#[test]
fn the_stage_is_heading_when_the_line_is_gone_and_the_heading_survives() {
    let (_dir, mut session, path) = opened("stage-heading", "a.md", &parts());
    call(&mut session, "nav.update", json!({"line": 13}));
    let new = format!(
        "inserted\n{}",
        parts().replace("paragraph number 3 of the file", "rewritten")
    );
    let (result, data) = reload_stage(&mut session, &path, &new);
    assert_eq!(result["stage"], "heading", "{result}");
    assert_eq!(data["stage"], "heading", "{data}");
}

#[test]
fn the_stage_is_line_when_neither_the_text_nor_the_heading_survives() {
    let (_dir, mut session, path) = opened("stage-line", "a.txt", "one\ntwo\nthree\nfour\nfive\n");
    call(&mut session, "nav.update", json!({"line": 3}));
    let (result, data) = reload_stage(&mut session, &path, "a\nb\nc\nd\ne\nf\n");
    assert_eq!(result["stage"], "line", "{result}");
    assert_eq!(data["stage"], "line", "{data}");
}

#[test]
fn a_reload_of_a_document_that_is_not_current_has_no_stage() {
    let (_dir, mut session, first) = opened("stage-other", "a.md", "# A\n");
    let second = PathBuf::from(&first).with_file_name("b.md");
    fs::write(&second, "# B\n").unwrap();
    call(
        &mut session,
        "doc.open",
        json!({"path": second.to_str().unwrap()}),
    );
    let (result, data) = reload_stage(&mut session, &first, "# A\n\nchanged\n");
    assert!(result.get("stage").is_none(), "{result}");
    assert!(data.get("stage").is_none(), "{data}");
}
