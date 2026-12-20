//! Opening another document than the current one, by `doc.open` or
//! `dir.open`, is a jump (P102, `docs/decisions.md`): it adds a history
//! entry, `nav.back` returns to the place left and `nav.forward` to the
//! document opened. Opening the current document adds none. Where the
//! location is in another file than the history's entry (after
//! `doc.close` of the current file), going through the history never
//! overwrites that entry.
//!
//! The files are `f0.txt` .. `f3.txt` of sixty lines in a temporary
//! directory, which also has the directory `d`.

use std::io::Write;
use std::process::{Command, Stdio};

use pathlamp_core::Session;
use serde_json::{Value, json};

const LINES: usize = 60;

struct Files {
    _dir: tempfile::TempDir,
    root: String,
    paths: Vec<String>,
    sub: String,
}

fn files() -> Files {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-open-jump-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let text: String = (1..=LINES).map(|n| format!("row {n}\n")).collect();
    let paths = (0..4)
        .map(|n| {
            let path = root.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    let sub = root.join("d");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("x.txt"), &text).unwrap();
    Files {
        _dir: dir,
        root: root.to_string_lossy().into_owned(),
        paths,
        sub: sub.to_string_lossy().into_owned(),
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn update(session: &mut Session, line: usize, top_line: usize) {
    call(
        session,
        "nav.update",
        json!({"line": line, "col": 3, "top_line": top_line}),
    );
}

fn place(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

/// The file and line the session shows, from its location.
fn shown(session: &mut Session) -> (String, u64) {
    let location = call(session, "session.info", json!({}))["location"].clone();
    place(&location)
}

/// The entries of `nav.history` as (path, line), and the index.
fn history(session: &mut Session) -> (Vec<(String, u64)>, u64) {
    let list = call(session, "nav.history", json!({}));
    let entries = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| place(&e["location"]))
        .collect();
    (entries, list["index"].as_u64().unwrap())
}

fn at(path: &str, line: u64) -> (String, u64) {
    (path.to_owned(), line)
}

#[test]
fn the_first_document_of_a_session_is_the_first_entry() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    assert_eq!(history(&mut session), (vec![at(&files.paths[0], 1)], 0));
}

#[test]
fn back_after_doc_open_returns_to_the_place_left_with_its_cursor_and_view() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 20, 15);

    open(&mut session, &files.paths[1]);

    let (entries, index) = history(&mut session);
    assert_eq!(
        entries,
        [at(&files.paths[0], 20), at(&files.paths[1], 1)],
        "nav.history lists the document opened"
    );
    assert_eq!(index, 1);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(&files.paths[0], 20));
    assert_eq!(back["pos"]["col"], 3, "the cursor reported");
    assert_eq!(back["view"]["top_line"], 15, "the view reported");
    assert_eq!(
        session.current_document().unwrap().path,
        files.paths[0],
        "the document left is the one shown"
    );
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(&files.paths[1], 1));
    assert_eq!(session.current_document().unwrap().path, files.paths[1]);
}

#[test]
fn back_after_dir_open_returns_to_the_place_left_with_its_cursor_and_view() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 20, 15);

    call(&mut session, "dir.open", json!({"path": files.sub}));

    let (entries, index) = history(&mut session);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(index, 1);
    assert_eq!(entries[1].0, files.sub, "the directory is listed");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(&files.paths[0], 20));
    assert_eq!(back["view"]["top_line"], 15);
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(forward["path"], files.sub.as_str());
}

#[test]
fn back_after_doc_open_of_a_directory_returns_to_the_place_left() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 20, 15);

    open(&mut session, &files.sub);

    assert_eq!(history(&mut session).0.len(), 2);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(&files.paths[0], 20));
}

#[test]
fn back_from_a_file_opened_while_a_directory_was_shown_returns_to_the_directory_place() {
    let files = files();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": files.root}));
    let listed = shown(&mut session);
    assert_eq!(history(&mut session), (vec![listed.clone()], 0));

    open(&mut session, &files.paths[1]);

    assert_eq!(history(&mut session).0.len(), 2);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), listed);
    assert_eq!(session.current_document().unwrap().path, files.root);
}

#[test]
fn a_document_opened_after_back_discards_the_entries_ahead() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[1], "line": 10}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[2], "line": 20}),
    );
    call(&mut session, "nav.back", json!({"count": 2}));
    assert_eq!(history(&mut session).1, 0);

    open(&mut session, &files.paths[3]);

    assert_eq!(
        history(&mut session),
        (vec![at(&files.paths[0], 1), at(&files.paths[3], 1)], 1),
        "the entries ahead are gone, as after any jump"
    );
    let error = session.dispatch("nav.forward", json!({})).unwrap_err();
    assert_eq!(error.code(), 1002);
}

#[test]
fn several_documents_opened_in_a_row_are_gone_back_through_one_by_one() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 5, 1);
    open(&mut session, &files.paths[1]);
    update(&mut session, 6, 1);
    open(&mut session, &files.paths[2]);
    update(&mut session, 7, 1);
    open(&mut session, &files.paths[3]);
    assert_eq!(history(&mut session).0.len(), 4);

    for (path, line) in [(2, 7), (1, 6), (0, 5)] {
        let back = call(&mut session, "nav.back", json!({}));
        assert_eq!(place(&back), at(&files.paths[path], line));
        assert_eq!(session.current_document().unwrap().path, files.paths[path]);
    }
    for (path, line) in [(1, 6), (2, 7), (3, 1)] {
        let forward = call(&mut session, "nav.forward", json!({}));
        assert_eq!(place(&forward), at(&files.paths[path], line));
    }
}

#[test]
fn opening_the_current_document_adds_no_entry_and_keeps_the_entries_ahead() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[1], "line": 10}),
    );
    call(&mut session, "nav.back", json!({}));
    let before = history(&mut session);
    assert_eq!(before.0.len(), 2);

    open(&mut session, &files.paths[0]);

    assert_eq!(history(&mut session), before);
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(&files.paths[1], 10));
}

#[test]
fn opening_the_current_document_by_another_spelling_adds_no_entry_either() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[1], "line": 10}),
    );
    call(&mut session, "nav.back", json!({}));
    let before = history(&mut session);

    for spelling in [
        format!("{}/./f0.txt", files.root),
        format!("{}/d/../f0.txt", files.root),
    ] {
        open(&mut session, &spelling);
        assert_eq!(history(&mut session), before, "{spelling}");
    }
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(&files.paths[1], 10));
}

#[test]
fn opening_the_current_directory_adds_no_entry() {
    let files = files();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": files.sub}));
    open(&mut session, &files.paths[0]);
    call(&mut session, "nav.back", json!({}));
    let before = history(&mut session);
    assert_eq!(before.0.len(), 2);

    call(&mut session, "dir.open", json!({"path": files.sub}));
    open(&mut session, &files.sub);

    assert_eq!(history(&mut session), before);
}

#[test]
fn the_previous_place_mark_is_the_place_left_as_after_goto() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 20, 15);

    open(&mut session, &files.paths[1]);

    let mark = call(&mut session, "mark.get", json!({"name": "'"}));
    assert_eq!(place(&mark), at(&files.paths[0], 20));
}

#[test]
fn the_previous_place_mark_is_the_place_left_by_dir_open() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 20, 15);

    call(&mut session, "dir.open", json!({"path": files.sub}));

    let mark = call(&mut session, "mark.get", json!({"name": "'"}));
    assert_eq!(place(&mark), at(&files.paths[0], 20));
}

#[test]
fn a_generated_document_as_the_place_left_is_gone_back_to() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(&mut session, "help.open", json!({}));
    let help = shown(&mut session);
    assert_eq!(help.0, "help:keys");
    call(
        &mut session,
        "nav.update",
        json!({"line": 2, "top_line": 1}),
    );
    let left = shown(&mut session);

    open(&mut session, &files.paths[1]);

    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), left);
    assert_eq!(session.current_document().unwrap().path, "help:keys");
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(&files.paths[1], 1));
}

/// Runs the test `name` again in a process whose standard input is
/// `stdin`, so that `doc.open path=-` has something to read; the test
/// body runs in that process (`CHILD` is set there).
fn with_stdin(name: &str, stdin: &str, body: impl FnOnce()) {
    if std::env::var_os("PATHLAMP_TEST_STDIN_CHILD").is_some() {
        return body();
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("PATHLAMP_TEST_STDIN_CHILD", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn standard_input_as_the_place_left_is_gone_back_to() {
    with_stdin(
        "standard_input_as_the_place_left_is_gone_back_to",
        "one\ntwo\nthree\nfour\n",
        || {
            let files = files();
            let mut session = Session::new();
            open(&mut session, &files.paths[0]);
            open(&mut session, "-");
            update(&mut session, 3, 1);
            let left = shown(&mut session);
            assert_eq!(left, at("-", 3));

            open(&mut session, &files.paths[1]);

            let back = call(&mut session, "nav.back", json!({}));
            assert_eq!(place(&back), left);
            assert_eq!(session.current_document().unwrap().path, "-");
            let forward = call(&mut session, "nav.forward", json!({}));
            assert_eq!(place(&forward), at(&files.paths[1], 1));
        },
    );
}

#[test]
fn standard_input_opened_is_a_jump_that_back_returns_from() {
    with_stdin(
        "standard_input_opened_is_a_jump_that_back_returns_from",
        "one\ntwo\n",
        || {
            let files = files();
            let mut session = Session::new();
            open(&mut session, &files.paths[0]);
            update(&mut session, 9, 5);

            open(&mut session, "-");

            assert_eq!(history(&mut session).0.len(), 2);
            let back = call(&mut session, "nav.back", json!({}));
            assert_eq!(place(&back), at(&files.paths[0], 9));
            let forward = call(&mut session, "nav.forward", json!({}));
            assert_eq!(place(&forward), at("-", 1));
        },
    );
}

/// `f0`, `f1` and `f2` visited by `nav.goto` (the history is
/// `[f0:1, f1:10, f2:20]`, at the last), then `f2` closed: the current
/// document is another one, the history's current entry is still `f2`'s.
fn closed_the_current_file(files: &Files) -> Session {
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[1], "line": 10}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[2], "line": 20}),
    );
    call(&mut session, "doc.close", json!({"path": files.paths[2]}));
    session
}

#[test]
fn back_after_the_current_file_was_closed_loses_no_entry() {
    let files = files();
    let mut session = closed_the_current_file(&files);
    let (before, _) = history(&mut session);
    assert_eq!(before.len(), 3);

    call(&mut session, "nav.back", json!({}));

    assert_eq!(history(&mut session).0, before, "the entry of f2 is kept");
    let forward = call(&mut session, "nav.forward", json!({}));
    assert_eq!(place(&forward), at(&files.paths[2], 20));
    assert_eq!(history(&mut session).0, before);
}

#[test]
fn jump_after_the_current_file_was_closed_loses_no_entry() {
    let files = files();
    let mut session = closed_the_current_file(&files);
    let (before, _) = history(&mut session);

    for index in [0, 2, 1] {
        call(&mut session, "nav.jump", json!({ "index": index }));
        assert_eq!(history(&mut session).0, before, "after jump {index}");
        assert_eq!(shown(&mut session), before[index].clone());
    }
}

#[test]
fn forward_after_the_current_file_was_closed_loses_no_entry() {
    let files = files();
    let mut session = closed_the_current_file(&files);
    call(&mut session, "nav.back", json!({"count": 2}));
    call(&mut session, "doc.close", json!({"path": files.paths[0]}));
    let (before, _) = history(&mut session);

    call(&mut session, "nav.forward", json!({}));

    assert_eq!(history(&mut session).0, before);
    assert_eq!(shown(&mut session), before[1].clone());
}

#[test]
fn a_failed_open_changes_nothing() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    update(&mut session, 20, 15);
    let before = (
        history(&mut session),
        shown(&mut session),
        call(&mut session, "mark.list", json!({})),
    );
    let generation = session.generation();

    for (method, path) in [
        ("doc.open", format!("{}/missing.txt", files.root)),
        ("doc.open", format!("{}/missing", files.sub)),
        ("dir.open", format!("{}/missing", files.root)),
    ] {
        assert!(
            session.dispatch(method, json!({ "path": path })).is_err(),
            "{method} {path}"
        );
    }

    assert_eq!(
        (
            history(&mut session),
            shown(&mut session),
            call(&mut session, "mark.list", json!({}))
        ),
        before
    );
    assert_eq!(session.generation(), generation);
    assert_eq!(session.current_document().unwrap().path, files.paths[0]);
}
