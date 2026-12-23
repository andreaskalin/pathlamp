//! Random sequences of the navigation commands over files that are
//! shortened, lengthened and emptied between the steps: no current
//! location and no history entry is outside its document.
//!
//! An entry is compared with the open document: one of a file that is
//! closed at the moment is not checked, and one of a file that changed on
//! disk and was not opened or reloaded since is compared with the text
//! the session has.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, current, entries, outside};
use proptest::prelude::*;
use serde_json::{Value, json};

const FILES: usize = 3;
/// The most steps in a sequence.
const STEPS: usize = 30;

#[derive(Clone, Debug)]
enum Op {
    Open(usize),
    Close(usize),
    CloseCurrent,
    /// `help.open`, or the close of the help.
    Help(bool),
    Goto(usize, usize),
    /// The cursor taken to this line of the current document, or its
    /// last, as a client reports it.
    Cursor(usize),
    Back(u64),
    Forward(u64),
    Jump(u64),
    SetMark(&'static str),
    JumpMark(&'static str),
    /// `search.filter_lines` of a file, or of the current document.
    Filter(Option<usize>, &'static str),
    Search(&'static str),
    Update(&'static str),
    Accept,
    Abort,
    Reload(Option<usize>),
    /// The file written anew on disk with this many lines.
    Write(usize, usize),
}

fn op() -> impl Strategy<Value = Op> {
    let file = 0..FILES;
    let line = prop::sample::select(vec![1usize, 2, 7, 10, 50, 60]);
    let size = prop::sample::select(vec![0usize, 2, 10, 60, 90]);
    let pattern = prop::sample::select(vec!["row", "row 7", "zz"]);
    let mark = prop::sample::select(vec!["a", "B"]);
    let previous = prop::sample::select(vec!["a", "B", "'"]);
    prop_oneof![
        3 => file.clone().prop_map(Op::Open),
        3 => file.clone().prop_map(Op::Close),
        1 => Just(Op::CloseCurrent),
        1 => any::<bool>().prop_map(Op::Help),
        3 => (file.clone(), line.clone()).prop_map(|(f, l)| Op::Goto(f, l)),
        4 => line.prop_map(Op::Cursor),
        3 => (1u64..4).prop_map(Op::Back),
        1 => (1u64..3).prop_map(Op::Forward),
        2 => (0u64..8).prop_map(Op::Jump),
        1 => mark.prop_map(Op::SetMark),
        2 => previous.prop_map(Op::JumpMark),
        3 => (prop::option::of(file.clone()), pattern.clone())
            .prop_map(|(f, p)| Op::Filter(f, p)),
        2 => pattern.clone().prop_map(Op::Search),
        1 => pattern.prop_map(Op::Update),
        1 => Just(Op::Accept),
        2 => Just(Op::Abort),
        1 => prop::option::of(file.clone()).prop_map(Op::Reload),
        3 => (file, size).prop_map(|(f, n)| Op::Write(f, n)),
    ]
}

fn write(path: &str, lines: usize) {
    let text: String = (1..=lines).map(|l| format!("row {l}\n")).collect();
    std::fs::write(path, text).unwrap();
}

/// Does `op`. A command may refuse: there is nothing to go back to, no
/// search to abort, a line the file no longer has.
fn step(session: &mut Session, paths: &[String], op: &Op) {
    let with_path = |method: &'static str, file: &Option<usize>| match file {
        Some(f) => (method, json!({"path": paths[*f]})),
        None => (method, json!({})),
    };
    let (method, params): (&str, Value) = match op {
        Op::Open(f) => ("doc.open", json!({"path": paths[*f]})),
        Op::Close(f) => ("doc.close", json!({"path": paths[*f]})),
        Op::CloseCurrent => ("doc.close", json!({})),
        Op::Help(true) => ("help.open", json!({})),
        Op::Help(false) => ("doc.close", json!({"path": "help:keys"})),
        Op::Goto(f, line) => ("nav.goto", json!({"path": paths[*f], "line": line})),
        Op::Cursor(line) => {
            let Some(document) = session.current_document() else {
                return;
            };
            let line = (*line).min(document.text.line_count());
            ("nav.update", json!({"line": line, "top_line": line}))
        }
        Op::Back(count) => ("nav.back", json!({ "count": count })),
        Op::Forward(count) => ("nav.forward", json!({ "count": count })),
        Op::Jump(index) => ("nav.jump", json!({ "index": index })),
        Op::SetMark(name) => ("mark.set", json!({ "name": name })),
        Op::JumpMark(name) => ("mark.jump", json!({ "name": name })),
        Op::Filter(file, pattern) => {
            let (method, mut params) = with_path("search.filter_lines", file);
            params["pattern"] = json!(pattern);
            (method, params)
        }
        Op::Search(pattern) => ("search.start", json!({ "pattern": pattern })),
        Op::Update(pattern) => ("search.update", json!({ "pattern": pattern })),
        Op::Accept => ("search.accept", json!({})),
        Op::Abort => ("search.abort", json!({})),
        Op::Reload(file) => with_path("doc.reload", file),
        Op::Write(f, lines) => return write(&paths[*f], *lines),
    };
    let _ = session.dispatch(method, params);
}

proptest! {
    #[test]
    fn no_location_and_no_history_entry_is_outside_its_document(
        ops in proptest::collection::vec(op(), 1..=STEPS)
    ) {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-places-")
            .tempdir()
            .unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let paths: Vec<String> = (0..FILES)
            .map(|n| root.join(format!("f{n}.txt")).to_string_lossy().into_owned())
            .collect();
        paths.iter().for_each(|path| write(path, 60));
        let mut session = Session::new();
        call(&mut session, "doc.open", json!({"path": paths[0]}));
        for (number, op) in ops.iter().enumerate() {
            step(&mut session, &paths, op);
            let at = current(&mut session);
            if !at.is_null() {
                prop_assert_eq!(
                    outside(&mut session, &at),
                    None,
                    "the current location after step {} of {:?}",
                    number,
                    ops
                );
            }
            for (index, entry) in entries(&mut session).iter().enumerate() {
                prop_assert_eq!(
                    outside(&mut session, entry),
                    None,
                    "history entry {} after step {} of {:?}",
                    index,
                    number,
                    ops
                );
            }
        }
    }
}
