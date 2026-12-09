//! Long lines: core reads `source.long_line_threshold` when it parses a
//! file, wherever a file is parsed.

use std::time::{Duration, Instant};

use codeless_core::Session;
use serde_json::{Value, json};

fn write(name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("codeless-long-lines-")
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

fn guarded(document: &Value) -> Vec<bool> {
    document["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.get("guarded").is_some_and(|g| g == true))
        .collect()
}

fn set_threshold(session: &mut Session, value: u64) {
    session
        .dispatch(
            "config.set",
            json!({"name": "source.long_line_threshold", "value": value}),
        )
        .unwrap();
}

#[test]
fn doc_parse_guards_a_line_of_200_000_bytes_quickly() {
    let (_dir, path) = write(
        "bundle.js",
        &format!("{}\nvar b = 2;\n", "var a=1;".repeat(25_000)),
    );
    let mut session = Session::new();
    let started = Instant::now();
    let result = session
        .dispatch("doc.parse", json!({"path": path}))
        .unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "doc.parse took {:?}",
        started.elapsed()
    );
    assert_eq!(guarded(&result["document"]), [true, false]);
    let first = &result["document"]["blocks"][0];
    assert_eq!(first["spans"].as_array().unwrap().len(), 1);
    assert_eq!(first["spans"][0]["text"].as_str().unwrap().len(), 200_000);
}

#[test]
fn a_line_just_under_the_default_threshold_is_not_guarded() {
    let (_dir, path) = write("under.js", &format!("{}\n", "a".repeat(20_000)));
    let mut session = Session::new();
    let result = session
        .dispatch("doc.parse", json!({"path": path}))
        .unwrap();
    assert_eq!(guarded(&result["document"]), [false]);
    let (_dir, path) = write("over.js", &format!("{}\n", "a".repeat(20_001)));
    let result = session
        .dispatch("doc.parse", json!({"path": path}))
        .unwrap();
    assert_eq!(guarded(&result["document"]), [true]);
}

#[test]
fn config_set_changes_what_the_next_parse_guards() {
    let (_dir, path) = write("mid.js", &format!("{}\nshort\n", "a".repeat(1_500)));
    let mut session = Session::new();
    let before = session
        .dispatch("doc.parse", json!({"path": path.clone()}))
        .unwrap();
    assert_eq!(guarded(&before["document"]), [false, false]);
    set_threshold(&mut session, 1000);
    let after = session
        .dispatch("doc.parse", json!({"path": path}))
        .unwrap();
    assert_eq!(guarded(&after["document"]), [true, false]);
}

fn current_guarded(session: &mut Session) -> Vec<bool> {
    let blocks = session.dispatch("doc.blocks", json!({})).unwrap();
    guarded(&blocks)
}

#[test]
fn doc_blocks_and_doc_open_honour_the_option() {
    let (_dir, path) = write("a.js", &format!("{}\nx\n", "a".repeat(1_500)));
    let mut session = Session::new();
    set_threshold(&mut session, 1000);
    let blocks = session
        .dispatch("doc.blocks", json!({"path": path.clone()}))
        .unwrap();
    assert_eq!(guarded(&blocks), [true, false]);
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert_eq!(current_guarded(&mut session), [true, false]);
}

#[test]
fn navigation_and_marks_parse_with_the_option_too() {
    let (_dir, a) = write("na.js", &format!("{}\nx\n", "a".repeat(1_500)));
    let (_dir, b) = write("nb.js", &format!("x\n{}\n", "b".repeat(1_500)));
    let mut session = Session::new();
    set_threshold(&mut session, 1000);
    session
        .dispatch("nav.goto", json!({"path": a.clone()}))
        .unwrap();
    assert_eq!(current_guarded(&mut session), [true, false]);
    session.dispatch("mark.set", json!({"name": "A"})).unwrap();
    session.dispatch("nav.goto", json!({"path": b})).unwrap();
    assert_eq!(current_guarded(&mut session), [false, true]);
    session
        .dispatch("doc.close", json!({"path": a.clone()}))
        .unwrap();
    session.dispatch("nav.back", json!({})).unwrap();
    assert_eq!(current_guarded(&mut session), [true, false]);
    session.dispatch("doc.close", json!({"path": a})).unwrap();
    session.dispatch("mark.jump", json!({"name": "A"})).unwrap();
    assert_eq!(current_guarded(&mut session), [true, false]);
}
