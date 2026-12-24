//! A search looks only for what is shown (release 2,
//! search-only-what-is-shown): a key typed into a search whose pattern
//! matches everywhere, the matches of the rows of a screen, and a step to
//! a match near the cursor cost a small part of what the full list of the
//! same text does, measured here.

use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_search::{Matcher, Mode, Query};
use pathlamp_text::TextStore;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The least the full list must cost, in times what only looking for what
/// is shown does.
const TIMES: u32 = 10;

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn opened(source: &str) -> (TempDir, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-search-shown-cost-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("f.txt");
    std::fs::write(&path, source).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    (dir, session)
}

/// The fastest of three runs.
fn fastest(mut run: impl FnMut()) -> Duration {
    (0..3)
        .map(|_| {
            let started = Instant::now();
            run();
            started.elapsed()
        })
        .min()
        .expect("three runs")
}

/// What the full list of `pattern` in `source` costs.
fn full_list(source: &str, pattern: &str) -> Duration {
    let text = TextStore::from_bytes(source.as_bytes());
    let matcher = Matcher::new(&Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        ..Query::default()
    })
    .unwrap();
    fastest(|| assert!(!matcher.find(&text).is_empty()))
}

/// The matches of the screen: those of the bytes `start..end`.
fn screen(session: &mut Session, start: usize, end: usize) -> usize {
    let range = json!({ "start": { "offset": start }, "end": { "offset": end } });
    let params = json!({ "range": range, "index": false });
    let found = call(session, "search.matches", params);
    found["matches"].as_array().unwrap().len()
}

/// Some 2 MB in lines of 34 bytes.
fn lines() -> String {
    "    let other = call(a, b, c) + 1;\n".repeat(60_000)
}

#[test]
fn a_dot_typed_and_the_matches_of_the_screen_cost_little_of_the_full_list() {
    let source = lines();
    let full = full_list(&source, ".");
    let (_dir, mut session) = opened(&source);

    let started = fastest(|| {
        let params = json!({ "pattern": ".", "mode": "regex" });
        call(&mut session, "search.start", params);
        assert!(screen(&mut session, 0, 720) > 500);
    });
    let typed = fastest(|| {
        call(&mut session, "search.update", json!({ "pattern": "." }));
        assert!(screen(&mut session, 0, 720) > 500);
    });

    println!("start {started:?}, update {typed:?}, the full list {full:?}");
    assert!(
        started * TIMES < full && typed * TIMES < full,
        "start {started:?}, update {typed:?}, the full list {full:?}"
    );
}

#[test]
fn a_step_near_the_cursor_costs_little_of_the_full_list() {
    let source = lines();
    let full = full_list(&source, ".");
    let (_dir, mut session) = opened(&source);
    call(
        &mut session,
        "search.start",
        json!({ "pattern": "." , "mode": "regex" }),
    );
    call(&mut session, "search.accept", json!({}));
    // The middle of the text.
    let middle = source.len() / 2;
    call(&mut session, "nav.update", json!({ "line": 30_000 }));

    for method in ["search.next", "search.prev"] {
        let step = fastest(|| {
            call(&mut session, method, json!({ "count": 3 }));
            assert!(screen(&mut session, middle - 360, middle + 360) > 500);
        });
        println!("{method} {step:?}, the full list {full:?}");
        assert!(step * TIMES < full, "{method} {step:?}, all {full:?}");
    }
}

/// One line of 200 kB with `name` and then `v` in every 200 bytes: each
/// match of the second branch after a `name` reads to the end of the line
/// for the first, so the full list costs the square of the line's length.
#[test]
fn a_key_on_a_long_line_seen_from_its_start_costs_little_of_the_full_list() {
    let source = format!("name {}v", "-".repeat(194)).repeat(1000);
    let pattern = "name.*zzz|v";
    let full = full_list(&source, pattern);
    let (_dir, mut session) = opened(&source);
    let params = json!({ "pattern": pattern, "mode": "regex" });
    call(&mut session, "search.start", params);

    let typed = fastest(|| {
        call(&mut session, "search.update", json!({ "pattern": pattern }));
        // The `v` at 199 and the one at 399.
        assert_eq!(screen(&mut session, 0, 400), 2);
    });

    println!("update {typed:?}, the full list {full:?}");
    assert!(typed * TIMES < full, "update {typed:?}, all {full:?}");
}
