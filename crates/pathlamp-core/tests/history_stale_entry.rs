//! The history after `doc.open` of another file. `doc.open` is not a jump
//! and adds no history entry, so the current entry can be one of another
//! file than the document shown. Going through the history from there
//! must still show the entry gone to: its file, at its place.
//!
//! The files are `f0.txt`, `f1.txt` and `f2.txt` of sixty lines each, in
//! a temporary directory.

use pathlamp_core::Session;
use proptest::prelude::*;
use serde_json::{Value, json};

const LINES: usize = 60;

struct Files {
    _dir: tempfile::TempDir,
    paths: Vec<String>,
}

fn files() -> Files {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-history-stale-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let text: String = (1..=LINES).map(|n| format!("row {n}\n")).collect();
    let paths = (0..3)
        .map(|n| {
            let path = root.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    Files { _dir: dir, paths }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn goto(session: &mut Session, path: &str, line: usize) {
    call(session, "nav.goto", json!({"path": path, "line": line}));
}

fn jump(session: &mut Session, index: usize) -> Value {
    call(session, "nav.jump", json!({ "index": index }))
}

/// The entries of `nav.history` as (path, line), and the index.
fn history(session: &mut Session) -> (Vec<(String, u64)>, usize) {
    let list = call(session, "nav.history", json!({}));
    let entries = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| place(&e["location"]))
        .collect();
    (entries, list["index"].as_u64().unwrap() as usize)
}

fn place(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn shown(session: &mut Session) -> (String, u64) {
    let location = call(session, "session.info", json!({}))["location"].clone();
    (
        session.current_document().unwrap().path.clone(),
        place(&location).1,
    )
}

/// The file and line the session shows is the history entry it is at.
fn assert_at_its_entry(session: &mut Session, context: &str) {
    let (entries, index) = history(session);
    assert_eq!(
        shown(session),
        entries[index],
        "{context}: the document and line shown are those of the entry the history is at"
    );
}

/// `f0` at line 1 and line 10 in the history (the session at the second),
/// then `f1` opened with `doc.open`: the history is `[f0:1, f0:10]`, at
/// the entry 1, and the session shows `f1`.
fn opened_another(files: &Files) -> Session {
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[0], 10);
    open(&mut session, &files.paths[1]);
    session
}

#[test]
fn the_smallest_case_open_another_file_then_jump_to_the_only_entry_shows_it() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    open(&mut session, &files.paths[1]);
    assert_eq!(history(&mut session).0, [(files.paths[0].clone(), 1)]);

    let reached = jump(&mut session, 0);

    assert_eq!(place(&reached), (files.paths[0].clone(), 1));
    assert_eq!(shown(&mut session), (files.paths[0].clone(), 1));
    assert_at_its_entry(&mut session, "after nav.jump 0");
}

#[test]
fn jumping_to_the_entry_the_history_is_at_shows_it_after_doc_open_of_another_file() {
    let files = files();
    let mut session = opened_another(&files);
    let (entries, index) = history(&mut session);
    assert_eq!(index, 1);
    assert_eq!(entries[1], (files.paths[0].clone(), 10));

    let reached = jump(&mut session, 1);

    assert_eq!(place(&reached), (files.paths[0].clone(), 10));
    assert_eq!(shown(&mut session), (files.paths[0].clone(), 10));
    assert_eq!(
        history(&mut session).1,
        1,
        "the history is at the entry jumped to"
    );
    assert_at_its_entry(&mut session, "after nav.jump 1");
}

#[test]
fn jumping_to_each_entry_after_doc_open_of_another_file_shows_that_entry() {
    let files = files();
    for target in 0..2 {
        let mut session = opened_another(&files);
        let listed = history(&mut session).0[target].clone();

        jump(&mut session, target);

        assert_eq!(
            shown(&mut session),
            listed,
            "entry {target} as it was listed"
        );
        assert_eq!(history(&mut session).1, target);
    }
}

#[test]
fn jumping_to_the_entry_the_history_is_at_after_a_closed_current_file_shows_it() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[1], 20);
    goto(&mut session, &files.paths[2], 30);
    call(&mut session, "doc.close", json!({"path": files.paths[2]}));
    let listed = history(&mut session).0;
    let index = history(&mut session).1;

    jump(&mut session, index);

    assert_eq!(
        shown(&mut session),
        listed[index],
        "the closed file is read again"
    );
}

#[test]
fn jumping_to_a_closed_file_in_the_history_reads_it_again_at_its_place() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[1], 20);
    goto(&mut session, &files.paths[2], 30);
    call(&mut session, "doc.close", json!({"path": files.paths[1]}));

    jump(&mut session, 1);

    assert_eq!(shown(&mut session), (files.paths[1].clone(), 20));
}

#[test]
fn a_file_in_the_history_that_is_gone_is_an_error_and_nothing_moves() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[1], 20);
    goto(&mut session, &files.paths[2], 30);
    call(&mut session, "doc.close", json!({"path": files.paths[1]}));
    std::fs::remove_file(&files.paths[1]).unwrap();
    let before = (shown(&mut session), history(&mut session));

    let error = session.dispatch("nav.jump", json!({"index": 1}));

    assert!(error.is_err(), "the entry's file cannot be read: {error:?}");
    assert_eq!((shown(&mut session), history(&mut session)), before);
}

#[test]
fn back_and_forward_after_doc_open_of_another_file_show_the_entry_they_reach() {
    let files = files();
    let mut session = opened_another(&files);
    call(&mut session, "nav.back", json!({}));
    assert_at_its_entry(&mut session, "after nav.back");
    assert_ne!(
        shown(&mut session).0,
        files.paths[1],
        "left the file opened"
    );

    call(&mut session, "nav.forward", json!({}));

    assert_at_its_entry(&mut session, "after nav.forward");
}

#[derive(Debug, Clone)]
enum Op {
    Open(usize),
    Close(usize),
    Goto(usize, usize),
    Back(i64),
    Forward(i64),
    Jump(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..3usize).prop_map(Op::Open),
        (0..3usize).prop_map(Op::Close),
        (0..3usize, 1..=LINES).prop_map(|(f, l)| Op::Goto(f, l)),
        (1..3i64).prop_map(Op::Back),
        (1..3i64).prop_map(Op::Forward),
        (0..6usize).prop_map(Op::Jump),
    ]
}

proptest! {
    /// Opening, closing, jumping and going through the history in any
    /// order never panics, and after each move through the history the
    /// session shows the entry it went to.
    #[test]
    fn going_through_the_history_always_shows_the_entry_gone_to(
        ops in proptest::collection::vec(op(), 1..24)
    ) {
        let files = files();
        let mut session = Session::new();
        open(&mut session, &files.paths[0]);
        for op in &ops {
            let (method, params) = match op {
                Op::Open(f) => ("doc.open", json!({"path": files.paths[*f]})),
                Op::Close(f) => ("doc.close", json!({"path": files.paths[*f]})),
                Op::Goto(f, l) => ("nav.goto", json!({"path": files.paths[*f], "line": l})),
                Op::Back(n) => ("nav.back", json!({"count": n})),
                Op::Forward(n) => ("nav.forward", json!({"count": n})),
                Op::Jump(i) => ("nav.jump", json!({"index": i})),
            };
            let (listed, index) = history(&mut session);
            let wanted = match op {
                Op::Back(n) => index.checked_sub(*n as usize),
                Op::Forward(n) => Some(index + *n as usize),
                Op::Jump(i) => Some(*i),
                _ => None,
            };
            let moved = session.dispatch(method, params).is_ok();
            if let (true, Some(wanted)) = (moved, wanted) {
                prop_assert_eq!(
                    shown(&mut session),
                    listed[wanted].clone(),
                    "after {:?} of {:?}: the entry as it was listed",
                    op,
                    ops
                );
                assert_at_its_entry(&mut session, &format!("after {op:?} of {ops:?}"));
            }
        }
    }
}
