//! The history after `doc.open` of another file, which is a jump (P102),
//! and after `doc.close` of the current file, which leaves the history's
//! current entry at a file that is not the document shown. Going through
//! the history from there must show the entry gone to: its file, at its
//! place.
//!
//! The files are `f0.txt`, `f1.txt` and `f2.txt` of sixty lines each, in
//! a temporary directory.

use pathlamp_core::Session;
use proptest::prelude::*;
use serde_json::{Value, json};

const LINES: usize = 60;

struct Files {
    _dir: tempfile::TempDir,
    root: String,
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
    Files {
        _dir: dir,
        root: root.to_string_lossy().into_owned(),
        paths,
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

/// `f0` at line 1 and line 10 in the history, then `f1` opened with
/// `doc.open`, which is a jump (P102): the history is
/// `[f0:1, f0:10, f1:1]`, at the entry 2, and the session shows `f1`.
fn opened_another(files: &Files) -> Session {
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    goto(&mut session, &files.paths[0], 10);
    open(&mut session, &files.paths[1]);
    session
}

#[test]
fn the_smallest_case_open_another_file_then_jump_to_the_first_entry_shows_it() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    open(&mut session, &files.paths[1]);
    assert_eq!(
        history(&mut session).0,
        [(files.paths[0].clone(), 1), (files.paths[1].clone(), 1)],
        "the file opened is an entry"
    );

    let reached = jump(&mut session, 0);

    assert_eq!(place(&reached), (files.paths[0].clone(), 1));
    assert_eq!(shown(&mut session), (files.paths[0].clone(), 1));
    assert_at_its_entry(&mut session, "after nav.jump 0");
}

#[test]
fn jumping_to_the_entry_the_history_is_at_after_doc_open_shows_the_file_opened() {
    let files = files();
    let mut session = opened_another(&files);
    let (entries, index) = history(&mut session);
    assert_eq!(index, 2);
    assert_eq!(entries[2], (files.paths[1].clone(), 1));

    let reached = jump(&mut session, 2);

    assert_eq!(place(&reached), (files.paths[1].clone(), 1));
    assert_eq!(shown(&mut session), (files.paths[1].clone(), 1));
    assert_eq!(
        history(&mut session).0,
        entries,
        "no entry is lost or added"
    );
    assert_at_its_entry(&mut session, "after nav.jump 2");
}

#[test]
fn jumping_to_each_entry_after_doc_open_of_another_file_shows_that_entry() {
    let files = files();
    for target in 0..3 {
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
    OpenDir,
    OpenHelp,
    Close(usize),
    CloseDir,
    CloseHelp,
    Goto(usize, usize),
    Back(i64),
    Forward(i64),
    Jump(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..3usize).prop_map(Op::Open),
        Just(Op::OpenDir),
        Just(Op::OpenHelp),
        (0..3usize).prop_map(Op::Close),
        Just(Op::CloseDir),
        Just(Op::CloseHelp),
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
                Op::OpenDir => ("dir.open", json!({"path": files.root})),
                Op::OpenHelp => ("help.open", json!({})),
                Op::Close(f) => ("doc.close", json!({"path": files.paths[*f]})),
                Op::CloseDir => ("doc.close", json!({"path": files.root})),
                Op::CloseHelp => ("doc.close", json!({"path": "help:keys"})),
                Op::Goto(f, l) => ("nav.goto", json!({"path": files.paths[*f], "line": l})),
                Op::Back(n) => ("nav.back", json!({"count": n})),
                Op::Forward(n) => ("nav.forward", json!({"count": n})),
                Op::Jump(i) => ("nav.jump", json!({"index": i})),
            };
            let (listed, index) = history(&mut session);
            // The place left, when the history is at an entry of the
            // document shown: the one case in which the place left is the
            // entry the history is at.
            let left = session
                .current_document()
                .map(|d| d.path.clone())
                .filter(|path| listed.get(index).is_some_and(|e| e.0 == *path))
                .map(|_| shown(&mut session));
            let wanted = match op {
                Op::Back(n) => index.checked_sub(*n as usize),
                Op::Forward(n) => Some(index + *n as usize),
                Op::Jump(i) => Some(*i),
                _ => None,
            };
            let moved = session.dispatch(method, params).is_ok();
            if let Some(wanted) = wanted.filter(|w| *w < listed.len()) {
                // Every file and directory of the history exists, and
                // the entries of a closed help are gone (P103): going
                // to an entry that is listed never fails.
                prop_assert!(moved, "{:?} of {:?}: the entry {} is listed", op, ops, wanted);
            }
            if moved && matches!(op, Op::CloseHelp) {
                prop_assert!(
                    history(&mut session).0.iter().all(|e| e.0 != "help:keys"),
                    "after {:?}: the closed help has no entry",
                    ops
                );
            }
            if let (true, Some(wanted)) = (moved, wanted) {
                let mut expected = listed[wanted].clone();
                if wanted == index {
                    // The entry the history is at is rewritten with the
                    // location left first, so its place is the cursor's.
                    if let Some(left) = &left {
                        expected.1 = left.1;
                    }
                }
                prop_assert_eq!(
                    shown(&mut session),
                    expected,
                    "after {:?} of {:?}: the entry as it was listed",
                    op,
                    ops
                );
                assert_at_its_entry(&mut session, &format!("after {op:?} of {ops:?}"));
            }
            let target = match op {
                Op::Open(f) => Some(files.paths[*f].clone()),
                Op::OpenDir => Some(files.root.clone()),
                _ => None,
            };
            if let (Some(target), Some(left), true) = (target, left, moved) {
                // Opened a document other than the one shown: a jump, and
                // back shows the place left.
                if left.0 != target {
                    prop_assert!(
                        session.dispatch("nav.back", json!({})).is_ok(),
                        "after {:?} of {:?}: back from the document opened",
                        op,
                        ops
                    );
                    prop_assert_eq!(
                        shown(&mut session),
                        left,
                        "after {:?} of {:?}: back shows the place left",
                        op,
                        ops
                    );
                    prop_assert!(
                        session.dispatch("nav.forward", json!({})).is_ok(),
                        "after {:?} of {:?}: forward to the document opened",
                        op,
                        ops
                    );
                }
            }
        }
    }
}
