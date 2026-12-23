//! Marks through the dispatcher: `mark.set`, `mark.get`, `mark.list`,
//! `mark.delete` and `mark.jump`, on real files from `fixtures/`.

use pathlamp_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

const A: &str = "markdown/prompt.md";
const B: &str = "markdown/idea-review.md";
const C: &str = "markdown/blocks.md";

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn error(session: &mut Session, method: &str, params: Value) -> (i32, String) {
    let e = session.dispatch(method, params).unwrap_err();
    (e.code(), e.kind().to_owned())
}

fn open(session: &mut Session, name: &str) {
    call(session, "doc.open", json!({"path": fixture(name)}));
}

fn goto(session: &mut Session, name: &str, line: usize) {
    call(
        session,
        "nav.goto",
        json!({"path": fixture(name), "line": line}),
    );
}

fn place(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn at(name: &str, line: u64) -> (String, u64) {
    (fixture(name), line)
}

fn names(session: &mut Session) -> Vec<String> {
    call(session, "mark.list", json!({}))["marks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_local_mark_returns_to_its_exact_path_and_line() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, A, 7);
    assert_eq!(
        call(&mut session, "mark.set", json!({"name": "a"})),
        json!({})
    );
    goto(&mut session, A, 2);
    let reached = call(&mut session, "mark.jump", json!({"name": "a"}));
    assert_eq!(place(&reached), at(A, 7));
    assert_eq!(
        place(&call(&mut session, "mark.get", json!({"name": "a"}))),
        at(A, 7)
    );
}

#[test]
fn set_records_the_line_the_client_reported_not_the_last_jump() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, A, 3);
    call(&mut session, "nav.update", json!({"line": 12}));
    call(&mut session, "mark.set", json!({"name": "a"}));
    let mark = call(&mut session, "mark.get", json!({"name": "a"}));
    assert_eq!(place(&mark), at(A, 12));
}

#[test]
fn a_global_mark_set_with_a_path_is_reachable_from_any_document() {
    let mut session = Session::new();
    open(&mut session, A);
    call(
        &mut session,
        "mark.set",
        json!({"name": "A", "path": fixture(B), "line": 30}),
    );
    open(&mut session, C);
    let reached = call(&mut session, "mark.jump", json!({"name": "A"}));
    assert_eq!(place(&reached), at(B, 30));
    assert_eq!(session.current_document().unwrap().path, fixture(B));
    goto(&mut session, A, 1);
    let reached = call(&mut session, "mark.jump", json!({"name": "A"}));
    assert_eq!(place(&reached), at(B, 30));
}

#[test]
fn set_with_a_line_and_no_path_uses_the_current_document() {
    let mut session = Session::new();
    open(&mut session, A);
    call(
        &mut session,
        "mark.set",
        json!({"name": "a", "line": 5, "col": 2}),
    );
    let mark = call(&mut session, "mark.get", json!({"name": "a"}));
    assert_eq!(place(&mark), at(A, 5));
    assert_eq!(mark["pos"]["col"], 2);
}

#[test]
fn list_has_globals_and_the_open_documents_locals_only() {
    let mut session = Session::new();
    open(&mut session, A);
    call(&mut session, "mark.set", json!({"name": "a"}));
    call(&mut session, "mark.set", json!({"name": "G"}));
    goto(&mut session, B, 3);
    call(&mut session, "mark.set", json!({"name": "b"}));
    assert_eq!(names(&mut session), ["G", "b"]);
    let listed = call(&mut session, "mark.list", json!({}));
    assert_eq!(place(&listed["marks"][1]["location"]), at(B, 3));
    goto(&mut session, A, 1);
    assert_eq!(names(&mut session), ["G", "a"]);
    goto(&mut session, C, 1);
    assert_eq!(names(&mut session), ["G"]);
}

#[test]
fn delete_removes_the_mark() {
    let mut session = Session::new();
    open(&mut session, A);
    call(&mut session, "mark.set", json!({"name": "a"}));
    call(&mut session, "mark.delete", json!({"name": "a"}));
    assert_eq!(
        error(&mut session, "mark.get", json!({"name": "a"})),
        (1001, "mark.not_set".into())
    );
    assert_eq!(
        error(&mut session, "mark.delete", json!({"name": "a"})),
        (1001, "mark.not_set".into())
    );
    assert_eq!(
        error(&mut session, "mark.jump", json!({"name": "a"})),
        (1001, "mark.not_set".into())
    );
}

#[test]
fn a_local_mark_is_not_visible_from_another_document() {
    let mut session = Session::new();
    open(&mut session, A);
    call(&mut session, "mark.set", json!({"name": "a"}));
    goto(&mut session, B, 1);
    assert_eq!(
        error(&mut session, "mark.get", json!({"name": "a"})),
        (1001, "mark.not_set".into())
    );
}

#[test]
fn a_jump_by_goto_or_mark_leaves_the_place_it_came_from_as_the_quote_mark() {
    let mut session = Session::new();
    open(&mut session, A);
    assert_eq!(
        error(&mut session, "mark.get", json!({"name": "'"})),
        (1001, "mark.not_set".into())
    );
    call(&mut session, "nav.update", json!({"line": 4}));
    goto(&mut session, B, 40);
    let previous = call(&mut session, "mark.get", json!({"name": "'"}));
    assert_eq!(place(&previous), at(A, 4));
    call(
        &mut session,
        "mark.set",
        json!({"name": "a", "path": fixture(C), "line": 9}),
    );
    goto(&mut session, C, 1);
    call(&mut session, "mark.jump", json!({"name": "a"}));
    let previous = call(&mut session, "mark.get", json!({"name": "'"}));
    assert_eq!(place(&previous), at(C, 1));
}

#[test]
fn jumping_to_the_quote_mark_swaps() {
    let mut session = Session::new();
    open(&mut session, A);
    goto(&mut session, B, 40);
    let first = call(&mut session, "mark.jump", json!({"name": "'"}));
    assert_eq!(place(&first), at(A, 1));
    let second = call(&mut session, "mark.jump", json!({"name": "'"}));
    assert_eq!(place(&second), at(B, 40));
}

#[test]
fn mark_jump_pushes_the_location_it_leaves_onto_the_history() {
    let mut session = Session::new();
    open(&mut session, A);
    call(
        &mut session,
        "mark.set",
        json!({"name": "G", "path": fixture(B), "line": 8}),
    );
    call(&mut session, "nav.update", json!({"line": 6}));
    call(&mut session, "mark.jump", json!({"name": "G"}));
    let history = call(&mut session, "nav.history", json!({}));
    let entries: Vec<_> = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| place(&e["location"]))
        .collect();
    assert_eq!(entries, [at(A, 6), at(B, 8)]);
    assert_eq!(history["index"], 1);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(place(&back), at(A, 6));
}

#[test]
fn a_mark_whose_file_is_gone_is_target_missing() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-marks-")
        .tempdir()
        .unwrap();
    let file = temp.path().join("gone.md");
    std::fs::write(&file, "one\ntwo\n").unwrap();
    let path = std::fs::canonicalize(&file).unwrap();
    let mut session = Session::new();
    open(&mut session, A);
    call(
        &mut session,
        "mark.set",
        json!({"name": "G", "path": path.to_str().unwrap(), "line": 2}),
    );
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        error(&mut session, "mark.jump", json!({"name": "G"})),
        (1001, "mark.target_missing".into())
    );
    assert_eq!(session.current_document().unwrap().path, fixture(A));
}

#[test]
fn a_mark_in_a_closed_file_that_changed_keeps_its_line_and_the_column_it_still_has() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-marks-")
        .tempdir()
        .unwrap();
    let file = temp.path().join("changed.txt");
    std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
    let path = std::fs::canonicalize(&file).unwrap();
    for (now, col, offset) in [
        ("one\ntwo\nthree\n", 4, 11),
        ("a longer one\ntwo\nthree\n", 4, 20),
        ("one\ntwo\n3\n", 1, 8),
    ] {
        std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
        let mut session = Session::new();
        open(&mut session, A);
        call(
            &mut session,
            "mark.set",
            json!({"name": "G", "path": path.to_str().unwrap(), "line": 3, "col": 4}),
        );
        std::fs::write(&file, now).unwrap();
        let reached = call(&mut session, "mark.jump", json!({"name": "G"}));
        assert_eq!(
            reached["pos"],
            json!({"line": 3, "col": col, "offset": offset}),
            "{now:?}"
        );
    }
}

#[test]
fn bad_names_and_positions_are_invalid_params() {
    let mut session = Session::new();
    open(&mut session, A);
    for name in ["'", "1", "ab", ""] {
        assert_eq!(
            error(&mut session, "mark.set", json!({"name": name})),
            (-32602, "mark.invalid_name".into()),
            "{name:?}"
        );
    }
    assert_eq!(
        error(&mut session, "mark.get", json!({"name": "ab"})).0,
        -32602
    );
    assert_eq!(
        error(
            &mut session,
            "mark.set",
            json!({"name": "a", "line": 100000})
        )
        .0,
        -32602
    );
}

#[test]
fn set_with_nothing_open_and_no_path_is_not_found() {
    let mut session = Session::new();
    assert_eq!(
        error(&mut session, "mark.set", json!({"name": "a"})),
        (1001, "nav.no_document".into())
    );
    assert!(names(&mut session).is_empty());
}
