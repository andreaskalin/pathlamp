//! `search.headings` through `Session::dispatch`: the open document's
//! outline, fuzzy-matched by heading text.

use std::path::PathBuf;

use codeless_core::Session;
use serde_json::{Value, json};

fn scratch(name: &str, content: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("search_headings");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path.to_string_lossy().into_owned()
}

const NOTES: &str = "# Notes\n\n## Refinement\n\ntext\n\n## Acceptance criteria\n\n\
                     ### Execution notes\n";

fn opened(name: &str, content: &str) -> Session {
    let path = scratch(name, content);
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    session
}

fn headings(session: &mut Session, pattern: &str) -> Value {
    session
        .dispatch("search.headings", json!({"pattern": pattern}))
        .unwrap()
}

fn texts(answer: &Value) -> Vec<&str> {
    answer["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect()
}

#[test]
fn the_best_heading_comes_first_with_what_the_outline_gives() {
    let mut session = opened("notes.md", NOTES);
    let outline = session.dispatch("doc.outline", json!({})).unwrap();
    let answer = headings(&mut session, "refine");
    assert_eq!(answer["complete"], true);
    let first = &answer["headings"][0];
    assert_eq!(first["text"], "Refinement");
    assert!(first["score"].as_i64().unwrap() > 0);
    let given = outline["headings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["text"] == "Refinement")
        .unwrap();
    for key in ["level", "slug", "location"] {
        assert_eq!(first[key], given[key], "{key}");
    }
    assert!(!texts(&answer).contains(&"Acceptance criteria"));
}

#[test]
fn positions_spell_the_pattern_in_order() {
    let mut session = opened("notes.md", NOTES);
    let answer = headings(&mut session, "ecn");
    assert!(!answer["headings"].as_array().unwrap().is_empty());
    for h in answer["headings"].as_array().unwrap() {
        let chars: Vec<char> = h["text"].as_str().unwrap().chars().collect();
        let spelled: String = h["positions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| chars[i.as_u64().unwrap() as usize])
            .collect();
        assert_eq!(spelled.to_lowercase(), "ecn", "{h}");
    }
}

#[test]
fn the_empty_pattern_lists_every_heading_in_document_order() {
    let mut session = opened("notes.md", NOTES);
    let answer = headings(&mut session, "");
    assert_eq!(
        texts(&answer),
        vec![
            "Notes",
            "Refinement",
            "Acceptance criteria",
            "Execution notes"
        ]
    );
    for h in answer["headings"].as_array().unwrap() {
        assert_eq!(h["score"], 0);
        assert_eq!(h["positions"], json!([]));
    }
}

#[test]
fn smart_case_applies() {
    let mut session = opened("notes.md", NOTES);
    assert_eq!(texts(&headings(&mut session, "NOTES")), Vec::<&str>::new());
    assert!(texts(&headings(&mut session, "notes")).contains(&"Notes"));
}

#[test]
fn a_source_document_matches_its_definitions_once_highlighted() {
    let mut session = opened("defs.rs", "fn alpha() {}\n\nstruct Beta;\n");
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let answer = headings(&mut session, "bet");
    assert_eq!(answer["complete"], true);
    assert_eq!(texts(&answer), vec!["Beta"]);
    assert!(answer["headings"][0]["kind"].is_string());
}

#[test]
fn a_source_document_still_extracting_is_incomplete_with_no_headings() {
    let mut session = opened("pending.rs", "fn alpha() {}\n");
    let answer = headings(&mut session, "alpha");
    assert_eq!(answer, json!({"headings": [], "complete": false}));
}

#[test]
fn a_plain_text_document_gives_an_empty_complete_answer() {
    let mut session = opened("plain.txt", "# not a heading\n");
    assert_eq!(
        headings(&mut session, "x"),
        json!({"headings": [], "complete": true})
    );
}

#[test]
fn no_document_open_is_an_empty_answer_not_an_error() {
    assert_eq!(
        headings(&mut Session::new(), "x"),
        json!({"headings": [], "complete": true})
    );
}
