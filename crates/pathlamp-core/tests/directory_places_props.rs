//! Random sequences of the commands over a directory that is filtered,
//! whose folders are expanded and collapsed and which is listed again:
//! the current location is a place in its document, and so is every match
//! `search.matches` returns.
//!
//! The history is not compared: the entry of a place that is filtered
//! away or collapsed is kept as it was. It is compared once gone to.
//!
//! Apart from `history_places_props.rs`, whose saved seeds would give
//! other sequences with more operations.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, current, outside};
use proptest::prelude::*;
use serde_json::{Value, json};

/// The most steps in a sequence.
const STEPS: usize = 30;

/// The files of the directory: two folders, and files beside them.
const FILES: [&str; 14] = [
    "a/x1", "a/x2", "a/x3", "a/x4", "a/x5", "a/x6", "b/y1", "b/y2", "f1", "f2", "f3", "f4", "f5",
    "f6",
];

#[derive(Clone, Debug)]
enum Op {
    /// `dir.open` of the directory: listed afresh, unfiltered.
    DirOpen,
    FileOpen,
    Filter(&'static str),
    Expand(&'static str),
    Collapse(&'static str),
    /// The cursor, as a client reports it, at this line or the last, and
    /// column 1 or 2.
    Cursor(usize, usize),
    /// `nav.goto` this line of the directory.
    Goto(usize),
    Back(u64),
    Forward(u64),
    Jump(u64),
    SetMark,
    JumpMark,
    Search(&'static str),
    Update(&'static str),
    Accept,
    Abort,
}

fn op() -> impl Strategy<Value = Op> {
    let folder = prop::sample::select(vec!["a", "b"]);
    let text = prop::sample::select(vec!["", "x", "1", "f6", "zz"]);
    let pattern = prop::sample::select(vec!["f", "x5", "1", "zz"]);
    let line = prop::sample::select(vec![1usize, 2, 3, 7, 9, 14, 16]);
    prop_oneof![
        1 => Just(Op::DirOpen),
        2 => Just(Op::FileOpen),
        4 => text.prop_map(Op::Filter),
        3 => folder.clone().prop_map(Op::Expand),
        2 => folder.prop_map(Op::Collapse),
        4 => (line.clone(), 1usize..3).prop_map(|(l, c)| Op::Cursor(l, c)),
        2 => line.prop_map(Op::Goto),
        3 => (1u64..4).prop_map(Op::Back),
        1 => (1u64..3).prop_map(Op::Forward),
        1 => (0u64..8).prop_map(Op::Jump),
        1 => Just(Op::SetMark),
        1 => Just(Op::JumpMark),
        2 => pattern.clone().prop_map(Op::Search),
        1 => pattern.prop_map(Op::Update),
        1 => Just(Op::Accept),
        2 => Just(Op::Abort),
    ]
}

/// Does `op`. A command may refuse: the current document is no directory,
/// there is nothing to go back to, no search to abort.
fn step(session: &mut Session, root: &str, op: &Op) {
    let (method, params): (&str, Value) = match op {
        Op::DirOpen => ("dir.open", json!({ "path": root })),
        Op::FileOpen => ("doc.open", json!({"path": format!("{root}/f1")})),
        Op::Filter(text) => ("dir.filter", json!({ "text": text })),
        Op::Expand(path) => ("dir.expand", json!({ "path": path })),
        Op::Collapse(path) => ("dir.collapse", json!({ "path": path })),
        Op::Cursor(line, col) => {
            let Some(document) = session.current_document() else {
                return;
            };
            let line = (*line).min(document.text.line_count().max(1));
            let long = document.text.line_text(line).is_some_and(|l| l.len() > 1);
            let col = if long { *col } else { 1 };
            (
                "nav.update",
                json!({"line": line, "col": col, "top_line": line}),
            )
        }
        Op::Goto(line) => ("nav.goto", json!({"path": root, "line": line})),
        Op::Back(count) => ("nav.back", json!({ "count": count })),
        Op::Forward(count) => ("nav.forward", json!({ "count": count })),
        Op::Jump(index) => ("nav.jump", json!({ "index": index })),
        Op::SetMark => ("mark.set", json!({"name": "a"})),
        Op::JumpMark => ("mark.jump", json!({"name": "a"})),
        Op::Search(pattern) => ("search.start", json!({ "pattern": pattern })),
        Op::Update(pattern) => ("search.update", json!({ "pattern": pattern })),
        Op::Accept => ("search.accept", json!({})),
        Op::Abort => ("search.abort", json!({})),
    };
    let _ = session.dispatch(method, params);
}

/// What is wrong with the current location or a match.
fn wrong(session: &mut Session) -> Option<String> {
    let at = current(session);
    if !at.is_null()
        && let Some(wrong) = outside(session, &at)
    {
        return Some(wrong);
    }
    let length = session.current_document()?.text.text().len() as u64;
    let found = call(session, "search.matches", json!({}));
    let past = found["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["range"]["end"]["offset"].as_u64().unwrap() > length)?;
    Some(format!("a match past {length}: {past}"))
}

proptest! {
    #[test]
    fn the_location_in_a_directory_is_always_a_place_in_the_listing(
        ops in proptest::collection::vec(op(), 1..=STEPS)
    ) {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-directory-places-")
            .tempdir()
            .unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        for file in FILES {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let root = root.to_string_lossy().into_owned();
        let mut session = Session::new();
        call(&mut session, "dir.open", json!({"path": root}));
        for (number, op) in ops.iter().enumerate() {
            step(&mut session, &root, op);
            prop_assert_eq!(wrong(&mut session), None, "after step {} of {:?}", number, ops);
        }
    }
}
