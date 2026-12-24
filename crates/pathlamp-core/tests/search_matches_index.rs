//! `search.matches index=false` (release 2, search-only-what-is-shown):
//! only the matches that intersect `range`, each with its `range` and no
//! `index`; the same ones as with the index. With no range, all of them.
//! `index` omitted and true are as before.

mod search_model;

use std::io::Write;
use std::process::{Command, Stdio};

use pathlamp_core::Session;
use proptest::prelude::*;
use search_model::{call, ops, run, session, spans, texts};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Rows 1 to 40, with `zz` on lines 5, 15, 25 and 35 and `yy` on 8 and 18.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            5 | 15 | 25 | 35 => format!("zz here {n}\n"),
            8 | 18 => format!("yy here {n}\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

fn found(session: &mut Session, params: Value) -> Vec<Value> {
    let found = call(session, "search.matches", params.clone());
    found["matches"].as_array().unwrap().clone()
}

fn ranges(matches: &[Value]) -> Vec<Value> {
    matches.iter().map(|m| m["range"].clone()).collect()
}

/// `index=false` gives the ranges `index=true` and no `index` give, for no
/// range and for ranges of lines and of parts of the current document, and
/// no `index`. Returns how many matches there are in all.
fn assert_same(session: &mut Session, state: &str) -> usize {
    let lines = call(session, "doc.info", json!({}))["lines"]
        .as_u64()
        .unwrap_or(1);
    let at = |line: u64| json!({ "line": line.min(lines.max(1)) });
    let mut wanted = vec![None];
    for (start, end) in [(1, 1), (1, 6), (5, 6), (6, 15), (15, 26), (20, 40)] {
        wanted.push(Some(json!({ "start": at(start), "end": at(end) })));
    }
    let mut all = 0;
    for range in wanted {
        let params = |index: Option<bool>| {
            let mut params = serde_json::Map::new();
            if let Some(range) = &range {
                params.insert("range".into(), range.clone());
            }
            if let Some(index) = index {
                params.insert("index".into(), json!(index));
            }
            Value::Object(params)
        };
        // Without the index first: no full list has been asked for.
        let bare = found(session, params(Some(false)));
        let omitted = found(session, params(None));
        let indexed = found(session, params(Some(true)));
        assert_eq!(omitted, indexed, "{state} {range:?}");
        assert_eq!(ranges(&bare), ranges(&indexed), "{state} {range:?}");
        for m in &bare {
            let keys: Vec<&String> = m.as_object().unwrap().keys().collect();
            assert_eq!(keys, ["range"], "{state} {range:?}");
        }
        for m in &indexed {
            assert!(m["index"].is_u64(), "{state} {range:?}: {m}");
        }
        if range.is_none() {
            all = bare.len();
        }
    }
    all
}

fn opened(name: &str) -> (TempDir, Session, String) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-index-")
        .tempdir()
        .unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap().join(name);
    std::fs::write(&path, text()).unwrap();
    let path = path.to_string_lossy().into_owned();
    let mut session = session();
    call(&mut session, "doc.open", json!({ "path": path }));
    (dir, session, path)
}

#[test]
fn without_the_index_the_matches_are_the_same_in_every_state_of_a_search() {
    let (_dir, mut session, path) = opened("a.txt");
    let session = &mut session;
    let steps: Vec<(&str, Value, usize)> = vec![
        ("search.start", json!({ "pattern": "zz" }), 4),
        ("search.update", json!({ "pattern": "yy" }), 2),
        (
            "search.start",
            json!({ "pattern": "y+", "mode": "regex" }),
            2,
        ),
        // Not a pattern: the last one stays.
        ("search.update", json!({ "pattern": "(" }), 2),
        ("search.accept", json!({}), 2),
        ("search.clear", json!({}), 0),
        ("search.next", json!({}), 2),
        ("search.start", json!({ "pattern": "zz" }), 4),
        ("search.clear", json!({}), 0),
        ("search.abort", json!({}), 2),
        ("test.empty_line", json!({ "backward": false }), 2),
        ("search.start", json!({ "pattern": "" }), 0),
        ("search.abort", json!({}), 2),
        ("search.start", json!({ "pattern": "row" }), 34),
        ("doc.reload", json!({}), 34),
        ("search.accept", json!({}), 34),
        // Of another revision of the text: none until the next step.
        ("doc.reload", json!({}), 34),
        ("search.prev", json!({}), 34),
        ("search.start", json!({ "pattern": "zz" }), 4),
        ("doc.close", json!({ "path": path }), 0),
        ("doc.open", json!({ "path": path }), 4),
        ("search.accept", json!({}), 4),
        ("doc.close", json!({ "path": path }), 0),
        ("doc.open", json!({ "path": path }), 0),
    ];
    for (i, (method, params, matches)) in steps.into_iter().enumerate() {
        call(session, method, params);
        let state = format!("step {i}, {method}");
        if call(session, "session.info", json!({}))["location"].is_null() {
            let bare = found(session, json!({ "index": false }));
            assert_eq!(bare.len(), matches, "{state}");
            continue;
        }
        let all = assert_same(session, &state);
        // A reload of an unchanged file may or may not keep them.
        if !state.ends_with("doc.reload") {
            assert_eq!(all, matches, "{state}");
        }
    }
}

#[test]
fn without_the_index_another_document_has_no_matches_of_the_first() {
    let (dir, mut session, a) = opened("a.txt");
    let b = dir.path().join("b.txt");
    std::fs::write(&b, text()).unwrap();
    call(&mut session, "search.start", json!({ "pattern": "zz" }));
    call(&mut session, "search.accept", json!({}));

    call(&mut session, "nav.goto", json!({ "path": b }));
    assert_eq!(assert_same(&mut session, "the other"), 0);
    call(&mut session, "nav.goto", json!({ "path": a }));
    assert_eq!(assert_same(&mut session, "back"), 4);
    let range = json!({ "start": { "line": 90 }, "end": { "line": 91 } });
    for index in [true, false] {
        let params = json!({ "range": range, "index": index });
        let error = session.dispatch("search.matches", params).unwrap_err();
        assert_eq!(error.kind(), "doc.invalid_range", "index={index}");
    }
}

#[test]
fn without_the_index_a_generated_document_has_the_same_matches() {
    let (dir, mut session, _) = opened("a.txt");
    let search = |session: &mut Session, pattern: &str| {
        call(session, "search.start", json!({ "pattern": pattern }));
        call(session, "search.accept", json!({}));
    };

    call(
        &mut session,
        "search.filter_lines",
        json!({ "pattern": "zz" }),
    );
    search(&mut session, "here");
    assert_eq!(assert_same(&mut session, "results"), 4);

    call(&mut session, "dir.open", json!({ "path": dir.path() }));
    search(&mut session, "txt");
    assert_eq!(assert_same(&mut session, "a listing"), 1);
}

/// Standard input is read in a child process, which this test feeds.
#[test]
fn without_the_index_standard_input_has_the_same_matches() {
    const CHILD: &str = "PATHLAMP_TEST_MATCHES_STDIN";
    if std::env::var_os(CHILD).is_some() {
        // With no change poster, the input is read to its end at once.
        let mut session = Session::new();
        call(&mut session, "doc.open", json!({ "path": "-" }));
        call(&mut session, "search.start", json!({ "pattern": "zz" }));
        assert_eq!(assert_same(&mut session, "typed"), 4);
        call(&mut session, "search.accept", json!({}));
        assert_eq!(assert_same(&mut session, "accepted"), 4);
        return;
    }
    let name = "without_the_index_standard_input_has_the_same_matches";
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(report.contains("1 passed"), "{report}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// The model of `search_shown_model`, asked without the index too.
    #[test]
    fn without_the_index_the_matches_are_those_of_a_full_list(
        source in texts(),
        ops in ops(),
        spans in spans(),
    ) {
        run(&source, &ops, &spans, true);
    }
}
