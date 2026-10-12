//! `sym.outline` and the highlighting job's symbols beyond the outline
//! of a source file: documents that are no source code, the errors, and
//! what the job's own result carries.

use std::path::PathBuf;

use codeless_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn write(name: &str, content: &str) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("codeless-sym-outline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn no_symbols() -> Value {
    json!({"symbols": [], "source": "none", "complete": true})
}

#[test]
fn a_markdown_document_has_no_symbols_open_or_not_and_its_highlighting_upgrades_nothing() {
    let path = fixture("markdown/blocks.md");
    let mut session = Session::new();
    assert_eq!(
        call(&mut session, "sym.outline", json!({ "path": path })),
        no_symbols()
    );
    let events = session.registry().bus().subscribe("sym.upgraded");
    call(&mut session, "doc.open", json!({ "path": path }));
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols());
    let handle = session.highlight(None, None).unwrap();
    let result = session.wait_job(&handle.job, None).unwrap();
    assert!(result["lines"].as_u64().unwrap() > 0, "it has code blocks");
    assert_eq!(result["symbols"], json!([]));
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols());
    assert_eq!(events.try_iter().count(), 0);
}

#[test]
fn a_directory_document_has_no_symbols() {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({ "path": fixture("markdown") }),
    );
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols());
}

#[test]
fn sym_outline_without_a_path_needs_a_current_document() {
    let error = Session::new()
        .dispatch("sym.outline", json!({}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.no_current");
}

#[test]
fn sym_outline_of_a_missing_file_is_1001_and_of_a_directory_1003() {
    let mut session = Session::new();
    let error = session
        .dispatch("sym.outline", json!({"path": fixture("code") + "/nope.rs"}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.not_found");
    let error = session
        .dispatch("sym.outline", json!({"path": fixture("code")}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.unreadable");
}

#[test]
fn a_cold_outline_keeps_the_path_as_it_was_given() {
    let path = write("as-given.rs", "fn main() {}\n");
    let dir = std::path::Path::new(&path).parent().unwrap();
    let given = format!("{}/./as-given.rs", dir.display());
    let result = Session::new()
        .dispatch("sym.outline", json!({ "path": given }))
        .unwrap();
    assert_eq!(result["symbols"][0]["location"]["path"], given);
}

/// The job's result carries the definitions and the references, each
/// with its role, in source order whatever chunk was highlighted first.
#[test]
fn the_jobs_result_carries_definitions_and_references_in_source_order() {
    let text = std::fs::read_to_string(fixture("code/symbols.rs")).unwrap();
    let times = 1200usize.div_ceil(text.lines().count());
    let path = write("many.rs", &text.repeat(times));
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    let handle = session.highlight(None, Some(1100..1150)).unwrap();
    let result = session.wait_job(&handle.job, None).unwrap();
    let symbols = result["symbols"].as_array().unwrap();
    let count = |role: &str| symbols.iter().filter(|s| s["role"] == role).count();
    assert_eq!(count("definition"), 11 * times);
    assert_eq!(count("reference"), 5 * times);
    let offsets: Vec<u64> = symbols
        .iter()
        .map(|s| s["location"]["pos"]["offset"].as_u64().unwrap())
        .collect();
    assert!(offsets.is_sorted(), "source order");
    assert!(symbols.iter().all(|s| s["location"]["path"] == path));
    let outline = call(&mut session, "sym.outline", json!({}));
    let outline = outline["symbols"].as_array().unwrap();
    assert_eq!(outline.len(), 11 * times);
    assert!(
        outline.iter().all(|s| s.get("role").is_none()),
        "an entry of the outline is a definition and says no role"
    );
}
