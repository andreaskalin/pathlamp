//! A text or table file has no outline (P62): `doc.outline` does not
//! parse it as markdown, open or not.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::{Value, json};

fn scratch(name: &str, content: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("text_outline");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path.to_string_lossy().into_owned()
}

fn outline(session: &mut Session, params: Value) -> Value {
    session.dispatch("doc.outline", params).unwrap()
}

fn none() -> Value {
    json!({"headings": [], "complete": true})
}

fn texts(outline: &Value) -> Vec<String> {
    outline["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn an_open_text_document_has_no_headings() {
    let path = scratch("open.txt", "intro\n# Title\nmore\n");
    let mut session = Session::new();
    let opened = session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert_eq!(opened["kind"], "text");
    assert_eq!(outline(&mut session, json!({})), none());
    assert_eq!(outline(&mut session, json!({"path": path})), none());
}

#[test]
fn an_open_table_document_has_no_headings() {
    let path = scratch("open.csv", "# a,b\n1,2\n");
    let mut session = Session::new();
    let opened = session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert_eq!(opened["kind"], "table");
    assert_eq!(outline(&mut session, json!({})), none());
}

#[test]
fn a_text_file_that_is_not_open_has_no_headings() {
    let path = scratch("closed.txt", "# Title\n\nbody\n");
    let mut session = Session::new();
    assert_eq!(outline(&mut session, json!({"path": path})), none());
}

#[test]
fn markdown_files_keep_their_headings() {
    let mut session = Session::new();
    let md = scratch("closed.md", "# Title\n\n## Sub\n");
    assert_eq!(
        texts(&outline(&mut session, json!({"path": md}))),
        ["Title", "Sub"]
    );
    let bare = scratch("bare", "# Sniffed\n\ntext\n");
    assert_eq!(
        texts(&outline(&mut session, json!({"path": bare}))),
        ["Sniffed"]
    );
    session.dispatch("doc.open", json!({"path": bare})).unwrap();
    assert_eq!(texts(&outline(&mut session, json!({}))), ["Sniffed"]);
}

#[test]
fn a_source_file_keeps_its_definitions() {
    let path = scratch("defs.rs", "fn alpha() {}\n\nstruct Beta;\n");
    let mut session = Session::new();
    let result = outline(&mut session, json!({"path": path}));
    let names = texts(&result);
    assert!(names.contains(&"alpha".to_owned()), "{result}");
    assert!(names.contains(&"Beta".to_owned()), "{result}");
}

/// Check chosen: the document is 100 000 lines, each a markdown heading.
/// Parsed as markdown it would give 100 000 headings and take seconds
/// (30 s in a debug build). Not parsed, it gives none, which does not
/// depend on the machine's speed; the generous time bound only catches
/// a parse by an order of magnitude.
#[test]
fn a_huge_text_document_is_not_parsed() {
    let content: String = (0..100_000).map(|i| format!("# Title {i}\n")).collect();
    let path = scratch("huge.txt", &content);
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let started = Instant::now();
    let result = outline(&mut session, json!({}));
    let elapsed = started.elapsed();
    assert_eq!(result, none());
    assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");
}

/// What a client asks before it has an outline made.
#[test]
fn an_open_document_that_can_have_no_headings_says_so() {
    let mut session = Session::new();
    for (name, content, may) in [
        ("asked.txt", "# Title\n", false),
        ("asked.csv", "a,b\n1,2\n", false),
        ("asked.md", "no heading\n", true),
        ("asked.rs", "fn alpha() {}\n", true),
        // Of kind `text`, and data by what it holds.
        ("asked_data.txt", "{\"a\": 1}\n", true),
    ] {
        let path = scratch(name, content);
        assert!(session.may_have_outline(&path), "{name}, not open");
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        assert_eq!(session.may_have_outline(&path), may, "{name}");
    }
}
