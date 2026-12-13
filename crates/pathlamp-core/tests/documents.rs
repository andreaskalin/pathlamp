//! The session's open documents, current document and current location,
//! through `Session::dispatch` on real files from `fixtures/`.

use pathlamp_command::code;
use pathlamp_core::Session;
use proptest::prelude::*;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn open(session: &mut Session, name: &str) -> Value {
    session
        .dispatch("doc.open", json!({"path": fixture(name)}))
        .unwrap()
}

fn info(session: &mut Session) -> Value {
    session.dispatch("session.info", json!({})).unwrap()
}

fn error_code(session: &mut Session, method: &str, params: Value) -> i32 {
    session.dispatch(method, params).unwrap_err().code()
}

#[test]
fn open_makes_the_document_current_and_session_info_reports_it() {
    let mut session = Session::new();
    let opened = open(&mut session, "markdown/prompt.md");
    assert_eq!(opened["path"], fixture("markdown/prompt.md"));
    assert_eq!(opened["kind"], "markdown");
    assert!(opened["revision"].as_u64().unwrap() >= 1);
    assert!(opened["blocks"].as_u64().unwrap() > 0);
    let info = info(&mut session);
    assert_eq!(info["documents"].as_array().unwrap().len(), 1);
    assert_eq!(info["current"], fixture("markdown/prompt.md"));
    assert!(info["name"].is_string());
}

#[test]
fn a_relative_path_is_resolved_to_an_absolute_one() {
    let mut session = Session::new();
    let opened = session
        .dispatch(
            "doc.open",
            json!({"path": "../../fixtures/markdown/prompt.md"}),
        )
        .unwrap();
    assert_eq!(opened["path"], fixture("markdown/prompt.md"));
    assert!(std::path::Path::new(opened["path"].as_str().unwrap()).is_absolute());
}

#[test]
fn opening_the_same_path_relative_and_absolute_leaves_one_entry() {
    let mut session = Session::new();
    session
        .dispatch(
            "doc.open",
            json!({"path": "../../fixtures/markdown/prompt.md"}),
        )
        .unwrap();
    open(&mut session, "markdown/prompt.md");
    let list = session.dispatch("doc.list", json!({})).unwrap();
    assert_eq!(list["documents"].as_array().unwrap().len(), 1);
}

#[test]
fn list_after_two_files_returns_both_with_their_paths() {
    let mut session = Session::new();
    open(&mut session, "markdown/prompt.md");
    open(&mut session, "text/crlf.txt");
    let list = session.dispatch("doc.list", json!({})).unwrap();
    let paths: Vec<&str> = list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [fixture("markdown/prompt.md"), fixture("text/crlf.txt")]
    );
}

#[test]
fn opening_a_missing_file_is_1001_and_changes_nothing() {
    let mut session = Session::new();
    assert_eq!(
        error_code(
            &mut session,
            "doc.open",
            json!({"path": "/no/such/file.md"})
        ),
        code::NOT_FOUND
    );
    assert_eq!(info(&mut session)["current"], Value::Null);
}

#[test]
fn closing_the_current_falls_back_to_the_remaining_one() {
    let mut session = Session::new();
    open(&mut session, "markdown/prompt.md");
    open(&mut session, "text/crlf.txt");
    session.dispatch("doc.close", json!({})).unwrap();
    let info = info(&mut session);
    assert_eq!(info["documents"].as_array().unwrap().len(), 1);
    assert_eq!(info["current"], fixture("markdown/prompt.md"));
}

#[test]
fn closing_the_last_document_leaves_no_current_not_an_error() {
    let mut session = Session::new();
    open(&mut session, "markdown/prompt.md");
    session
        .dispatch("doc.close", json!({"path": fixture("markdown/prompt.md")}))
        .unwrap();
    let info = info(&mut session);
    assert_eq!(info["current"], Value::Null);
    assert_eq!(info["documents"], json!([]));
    assert_eq!(info["location"], Value::Null);
}

#[test]
fn closing_what_is_not_open_is_1001() {
    let mut session = Session::new();
    assert_eq!(
        error_code(&mut session, "doc.close", json!({})),
        code::NOT_FOUND
    );
    assert_eq!(
        error_code(&mut session, "doc.close", json!({"path": "/no/such"})),
        code::NOT_FOUND
    );
}

#[test]
fn info_of_an_open_path_and_of_the_current_document() {
    let mut session = Session::new();
    let opened = open(&mut session, "markdown/prompt.md");
    open(&mut session, "text/crlf.txt");
    let by_path = session
        .dispatch("doc.info", json!({"path": fixture("markdown/prompt.md")}))
        .unwrap();
    assert_eq!(by_path, opened);
    let current = session.dispatch("doc.info", json!({})).unwrap();
    assert_eq!(current["path"], fixture("text/crlf.txt"));
    assert_eq!(current["kind"], "text");
}

#[test]
fn info_on_a_path_that_is_not_open_is_1001() {
    let mut session = Session::new();
    open(&mut session, "markdown/prompt.md");
    assert_eq!(
        error_code(
            &mut session,
            "doc.info",
            json!({"path": fixture("text/crlf.txt")})
        ),
        code::NOT_FOUND
    );
    assert_eq!(
        error_code(&mut Session::new(), "doc.info", json!({})),
        code::NOT_FOUND
    );
}

#[test]
fn queries_without_a_path_act_on_the_current_document() {
    let mut session = Session::new();
    open(&mut session, "markdown/outline.md");
    let by_path = |session: &mut Session, method: &str| {
        session
            .dispatch(method, json!({"path": fixture("markdown/outline.md")}))
            .unwrap()
    };
    for method in ["doc.outline", "doc.text", "doc.blocks", "doc.links"] {
        let current = session.dispatch(method, json!({})).unwrap();
        assert_eq!(current, by_path(&mut session, method), "{method}");
    }
    assert!(
        !session.dispatch("doc.outline", json!({})).unwrap()["headings"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn queries_without_a_path_and_without_a_document_are_1001() {
    for method in ["doc.outline", "doc.text", "doc.blocks", "doc.links"] {
        assert_eq!(
            error_code(&mut Session::new(), method, json!({})),
            code::NOT_FOUND,
            "{method}"
        );
    }
}

#[test]
fn an_explicit_path_still_reads_the_file_without_opening_it() {
    let mut session = Session::new();
    session
        .dispatch("doc.text", json!({"path": fixture("text/crlf.txt")}))
        .unwrap();
    assert_eq!(info(&mut session)["documents"], json!([]));
}

#[test]
fn open_raises_the_generation_and_so_does_opening_the_same_path_again() {
    let mut session = Session::new();
    let g0 = info(&mut session)["generation"].as_u64().unwrap();
    open(&mut session, "markdown/prompt.md");
    let g1 = info(&mut session)["generation"].as_u64().unwrap();
    open(&mut session, "markdown/prompt.md");
    let after = info(&mut session);
    let g2 = after["generation"].as_u64().unwrap();
    assert!(g0 < g1 && g1 < g2);
    assert_eq!(after["location"]["path"], fixture("markdown/prompt.md"));
    assert_eq!(after["location"]["pos"]["line"], 1);
    // Asking does not move it.
    assert_eq!(info(&mut session)["generation"].as_u64().unwrap(), g2);
}

const PATHS: [&str; 3] = ["markdown/prompt.md", "text/crlf.txt", "markdown/links.md"];

#[derive(Debug, Clone)]
enum Step {
    Open(usize),
    Close(Option<usize>),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        (0..PATHS.len()).prop_map(Step::Open),
        proptest::option::of(0..PATHS.len()).prop_map(Step::Close),
    ];
    proptest::collection::vec(step, 0..24)
}

proptest! {
    #[test]
    fn current_is_an_open_document_or_none_when_nothing_is_open(steps in steps()) {
        let mut session = Session::new();
        for step in steps {
            match step {
                Step::Open(i) => {
                    session.dispatch("doc.open", json!({"path": fixture(PATHS[i])})).unwrap();
                }
                Step::Close(path) => {
                    let params = path.map_or(json!({}), |i| json!({"path": fixture(PATHS[i])}));
                    let _ = session.dispatch("doc.close", params);
                }
            }
            let info = session.dispatch("session.info", json!({})).unwrap();
            let open: Vec<&str> = info["documents"]
                .as_array().unwrap().iter()
                .map(|d| d["path"].as_str().unwrap()).collect();
            match info["current"].as_str() {
                Some(current) => prop_assert!(open.contains(&current)),
                None => prop_assert!(open.is_empty()),
            }
            let unique: std::collections::HashSet<_> = open.iter().collect();
            prop_assert_eq!(unique.len(), open.len());
        }
    }
}
