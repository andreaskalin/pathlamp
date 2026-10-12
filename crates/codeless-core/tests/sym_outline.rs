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
    assert_eq!(result["symbols"], 0);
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

/// The Rust fixture written out end to end until it has 1200 lines,
/// three chunks of the job: its path and how many times it repeats.
fn many(name: &str) -> (String, usize) {
    let text = std::fs::read_to_string(fixture("code/symbols.rs")).unwrap();
    let times = 1200usize.div_ceil(text.lines().count());
    (write(name, &text.repeat(times)), times)
}

/// The job's result says how many symbols were extracted, definitions
/// and references together, and lists none of them: the session has
/// them, in source order whatever chunk was highlighted first.
#[test]
fn the_jobs_result_counts_the_symbols_and_the_stored_ones_are_in_source_order() {
    let (path, times) = many("many.rs");
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    let handle = session.highlight(None, Some(1100..1150)).unwrap();
    let result = session.wait_job(&handle.job, None).unwrap();
    assert_eq!(result["symbols"], (12 + 6) * times);
    let outline = call(&mut session, "sym.outline", json!({}));
    let outline = outline["symbols"].as_array().unwrap();
    assert_eq!(outline.len(), 12 * times);
    let offsets: Vec<u64> = outline
        .iter()
        .map(|s| s["location"]["pos"]["offset"].as_u64().unwrap())
        .collect();
    assert!(offsets.is_sorted(), "source order");
    assert!(outline.iter().all(|s| s["location"]["path"] == path));
    assert!(
        outline.iter().all(|s| s.get("role").is_none()),
        "an entry of the outline is a definition and says no role"
    );
}

/// The finished events go to every subscriber and `job.status` copies
/// the result, on the main thread: a file's symbols are not in them.
#[test]
fn the_finished_events_of_a_file_with_many_definitions_hold_no_symbol_list() {
    let (path, times) = many("finished.rs");
    let mut session = Session::new();
    let events = session.registry().bus().subscribe("*.finished");
    call(&mut session, "doc.open", json!({ "path": path }));
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let finished: Vec<_> = events.try_iter().collect();
    let names: Vec<&str> = finished.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["job.finished", "doc.finished"]);
    for event in &finished {
        assert_eq!(
            event.data["result"]["symbols"],
            18 * times,
            "{}",
            event.name
        );
        assert!(
            event.data.to_string().len() < 1000,
            "{} is small: {}",
            event.name,
            event.data
        );
    }
    let status = call(&mut session, "job.status", json!({"job": handle.job}));
    assert_eq!(status["result"]["symbols"], 18 * times);
}
