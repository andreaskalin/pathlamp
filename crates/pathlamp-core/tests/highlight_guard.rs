//! The highlighting job never gives a guarded line, nor a line of a
//! markdown code block longer than the threshold, to the highlighter.

use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::{Value, json};

fn write(name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-highlight-guard-")
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, content).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

/// Opens `path` under `threshold` (when given), highlights it and waits:
/// the job's result, every token as (start, end, class), and how long
/// the job took.
fn highlight(path: &str, threshold: Option<u64>) -> (Value, Vec<(usize, usize, String)>, Duration) {
    let mut session = Session::new();
    if let Some(value) = threshold {
        session
            .dispatch(
                "config.set",
                json!({"name": "source.long_line_threshold", "value": value}),
            )
            .unwrap();
    }
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let events = session.registry().bus().subscribe("doc.progressed");
    let started = Instant::now();
    let handle = session.highlight(None, None).unwrap();
    let result = session.wait_job(&handle.job, None).unwrap();
    let took = started.elapsed();
    let tokens = events
        .try_iter()
        .filter(|e| e.name == "doc.progressed")
        .flat_map(|e| e.data["progress"]["tokens"].as_array().unwrap().clone())
        .map(|t| {
            (
                t["start"].as_u64().unwrap() as usize,
                t["end"].as_u64().unwrap() as usize,
                t["class"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    (result, tokens, took)
}

#[test]
fn a_guarded_line_gets_no_tokens_and_the_rest_of_the_file_does() {
    let long = format!("var s = \"{}\";", "ab".repeat(100_000));
    let text = format!("var a = 1;\n{long}\nvar b = 2;\n");
    let (_dir, path) = write("bundle.js", &text);
    let (result, tokens, took) = highlight(&path, None);
    let (from, to) = (11, 11 + long.len());
    assert!(
        tokens.iter().all(|&(s, e, _)| e <= from || s >= to),
        "a token lies inside the guarded line"
    );
    assert!(
        tokens
            .iter()
            .any(|&(s, _, ref c)| s == 0 && c == "token.keyword")
    );
    let last = text.rfind("var b").unwrap();
    assert!(
        tokens
            .iter()
            .any(|&(s, _, ref c)| s == last && c == "token.keyword")
    );
    assert_eq!(result["lines"], 3);
    assert!(took < Duration::from_secs(10), "the job took {took:?}");
}

#[test]
fn the_state_carries_over_a_skipped_line() {
    let text = format!("/* open\n{}\nend */ fn\n", "x".repeat(200));
    let (_dir, path) = write("carry.rs", &text);
    let (_, tokens, _) = highlight(&path, Some(100));
    let end = text.rfind("end */").unwrap();
    assert!(
        tokens
            .iter()
            .any(|&(s, e, ref c)| s <= end && e >= end + 6 && c == "token.comment"),
        "the comment goes on after the skipped line: {tokens:?}"
    );
    let start = text.find("/* open").unwrap();
    assert!(tokens.iter().all(|&(s, e, _)| e <= start + 7 || s >= end));
}

#[test]
fn a_line_just_under_the_threshold_is_highlighted() {
    let line = format!("let s = \"{}\";", "a".repeat(80));
    let (_dir, path) = write("under.rs", &format!("{line}\n"));
    let (_, tokens, _) = highlight(&path, Some(line.len() as u64));
    assert!(
        tokens
            .iter()
            .any(|&(s, _, ref c)| s == 0 && c == "token.keyword")
    );
    let (_, tokens, _) = highlight(&path, Some(line.len() as u64 - 1));
    assert!(tokens.is_empty(), "{tokens:?}");
}

#[test]
fn a_long_line_of_a_markdown_code_block_is_not_highlighted() {
    let long = format!("let s = \"{}\";", "a".repeat(300));
    let text = format!("# T\n\n```rust\nfn f() {{}}\n{long}\nfn g() {{}}\n```\n");
    let (_dir, path) = write("doc.md", &text);
    let (result, tokens, _) = highlight(&path, Some(100));
    let from = text.find("let s").unwrap();
    let to = from + long.len();
    assert!(
        tokens.iter().all(|&(s, e, _)| e <= from || s >= to),
        "{tokens:?}"
    );
    let f = text.find("fn f").unwrap();
    let g = text.find("fn g").unwrap();
    for at in [f, g] {
        assert!(
            tokens
                .iter()
                .any(|&(s, _, ref c)| s == at && c == "token.keyword")
        );
    }
    assert_eq!(result["lines"], 3);
}

#[test]
fn a_code_block_line_as_long_as_the_threshold_is_highlighted() {
    let line = format!("let s = \"{}\";", "a".repeat(80));
    let text = format!("```rust\n{line}\n```\n");
    let (_dir, path) = write("edge.md", &text);
    let (_, tokens, _) = highlight(&path, Some(line.len() as u64));
    let at = text.find("let s").unwrap();
    assert!(
        tokens
            .iter()
            .any(|&(s, _, ref c)| s == at && c == "token.keyword"),
        "{tokens:?}"
    );
}
