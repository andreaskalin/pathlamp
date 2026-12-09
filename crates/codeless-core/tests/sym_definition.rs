//! `sym.definition`: the definitions of the name under the reader's
//! cursor, followed when there is one and listed as a `results`
//! document when there are several. The index it asks is the one
//! `sym.search` asks, and what comes from the cache is not trusted.

mod sym_support;

use std::fs;
use std::path::Path;

use codeless_core::Session;
use serde_json::{Value, json};

use sym_support::{Instrumented, MAIN_RS, Scratch, call, finish_index, index_root, project, write};

/// The fixture project and a file with the one definition of
/// `unique_fn`, on its third line.
fn definitions_project(scratch: &Scratch) -> std::path::PathBuf {
    let root = project(scratch);
    write(&root, "lib/unique.rs", "// one\n\nfn unique_fn() {}\n");
    root
}

/// The word tier 1 gives in `source` for the fixture's Rust and Python.
fn tier_one() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "tree-sitter"
    } else {
        "scopes"
    }
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn definition(session: &mut Session, params: Value) -> Value {
    call(session, "sym.definition", params)
}

fn failure(session: &mut Session, params: Value) -> (i32, String, Option<Value>) {
    let error = session.dispatch("sym.definition", params).unwrap_err();
    (
        error.code(),
        error.kind().to_owned(),
        error.data("complete").cloned(),
    )
}

/// The path and line of the session's location.
fn here(session: &mut Session) -> (String, u64) {
    let location = &call(session, "session.info", json!({}))["location"];
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn candidate_paths(root: &Path, result: &Value) -> Vec<String> {
    result["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|c| {
            let path = Path::new(c["location"]["path"].as_str().unwrap());
            path.strip_prefix(root)
                .unwrap_or_else(|_| panic!("{} is outside the root", path.display()))
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn text_lines(session: &mut Session) -> Vec<String> {
    let text = call(session, "doc.text", json!({}));
    text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_name_with_one_definition_is_followed_at_once_and_back_returns() {
    let scratch = Scratch::new("def-unique");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = definition(&mut session, json!({"name": "unique_fn"}));
    assert_eq!(result["name"], "unique_fn");
    assert_eq!(result["followed"], true);
    assert_eq!(result["source"], tier_one());
    assert_eq!(candidate_paths(&root, &result), ["lib/unique.rs"]);
    assert_eq!(result["candidates"][0]["location"]["pos"]["line"], 3);
    assert_eq!(here(&mut session), (scratch.path("lib/unique.rs"), 3));
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], scratch.path("src/main.rs"));
}

#[test]
fn a_name_with_two_definitions_lists_the_one_in_the_current_directory_first() {
    let scratch = Scratch::new("def-two");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("tools/run.py"));
    let result = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["followed"], false);
    assert_eq!(
        candidate_paths(&root, &result),
        ["tools/run.py", "src/main.rs"]
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], "results:sym.definition:dispatch");
    assert_eq!(info["kind"], "results");
    let lines = text_lines(&mut session);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains("tools/run.py:1: ") && lines[0].ends_with("def dispatch(command):"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains("src/main.rs:1: ") && lines[1].ends_with("fn dispatch(command: &str) {"),
        "{}",
        lines[1]
    );
}

#[test]
fn following_the_first_entry_jumps_to_the_definition_and_back_twice_is_the_start() {
    let scratch = Scratch::new("def-follow");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("server.go"));
    let result = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(
        candidate_paths(&root, &result),
        ["src/main.rs", "tools/run.py"]
    );
    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["location"]["path"], scratch.path("src/main.rs"));
    assert_eq!(followed["location"]["pos"]["line"], 1);
    assert_eq!(here(&mut session), (scratch.path("src/main.rs"), 1));
    let list = call(&mut session, "nav.back", json!({}));
    assert_eq!(list["path"], "results:sym.definition:dispatch");
    let start = call(&mut session, "nav.back", json!({}));
    assert_eq!(start["path"], scratch.path("server.go"));
}

#[test]
fn with_the_cursor_on_a_call_the_name_under_it_is_looked_up() {
    let scratch = Scratch::new("def-cursor");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let call_site = MAIN_RS.rfind("dispatch(\"open\")").unwrap() + 2;
    call(&mut session, "nav.update", json!({ "offset": call_site }));
    let result = definition(&mut session, json!({}));
    assert_eq!(result["name"], "dispatch");
    assert_eq!(
        candidate_paths(&root, &result),
        ["src/main.rs", "tools/run.py"]
    );
}

#[test]
fn a_position_names_the_identifier_there_whatever_the_cursor() {
    let scratch = Scratch::new("def-position");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = definition(
        &mut session,
        json!({"path": scratch.path("src/main.rs"), "line": 10, "col": 6}),
    );
    assert_eq!(result["name"], "dispatch");
    assert_eq!(result["candidates"].as_array().unwrap().len(), 2);
}

#[test]
fn with_the_cursor_on_whitespace_there_is_no_identifier() {
    let scratch = Scratch::new("def-blank");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let in_the_indent = MAIN_RS.find("    display").unwrap() + 1;
    call(&mut session, "nav.update", json!({"offset": in_the_indent}));
    let (code, kind, _) = failure(&mut session, json!({}));
    assert_eq!((code, kind.as_str()), (1002, "sym.no_identifier"));
}

#[test]
fn a_name_nothing_defines_is_1001_with_a_complete_answer() {
    let scratch = Scratch::new("def-not-found");
    let root = definitions_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let (code, kind, complete) = failure(&mut session, json!({"name": "zzz"}));
    assert_eq!((code, kind.as_str()), (1001, "sym.not_found"));
    assert_eq!(complete, Some(json!(true)));
}

/// A session as a main loop holds it, over `scratch`'s cache, with
/// `src/main.rs` open and its symbols extracted.
fn served(scratch: &Scratch, source: &std::sync::Arc<Instrumented>) -> Session {
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    session.set_job_waker(|| {});
    open(&mut session, &scratch.path("src/main.rs"));
    let highlighting = session.highlight(None, None).unwrap();
    session.wait_job(&highlighting.job, None).unwrap();
    session
}

fn index_jobs(session: &mut Session) -> Vec<Value> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "sym.index")
        .cloned()
        .collect()
}

#[test]
fn with_no_index_it_answers_from_the_open_document_and_starts_the_index_job() {
    let scratch = Scratch::new("def-no-index");
    let root = project(&scratch);
    let source = Instrumented::held();
    let mut session = served(&scratch, &source);
    assert_eq!(index_jobs(&mut session), [] as [Value; 0], "none before");
    let result = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], false);
    assert_eq!(candidate_paths(&root, &result), ["src/main.rs"]);
    // The open document's own source names it.
    assert_eq!(result["source"], tier_one());
    source.until_asked();
    let jobs = index_jobs(&mut session);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(jobs[0]["state"], "running");

    source.release();
    session
        .wait_job(jobs[0]["job"].as_str().unwrap(), None)
        .unwrap();
    let again = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(again["complete"], true);
    assert_eq!(again["followed"], false);
    assert_eq!(
        candidate_paths(&root, &again),
        ["src/main.rs", "tools/run.py"]
    );
}

#[test]
fn a_name_not_found_while_no_index_exists_says_the_answer_is_not_complete() {
    let scratch = Scratch::new("def-not-yet");
    project(&scratch);
    let source = Instrumented::held();
    let mut session = served(&scratch, &source);
    let (code, kind, complete) = failure(&mut session, json!({"name": "zzz"}));
    assert_eq!((code, kind.as_str()), (1001, "sym.not_found"));
    assert_eq!(complete, Some(json!(false)));
    source.until_asked();
    assert_eq!(index_jobs(&mut session).len(), 1);
    finish_index(&mut session, &source);
}

#[test]
fn an_index_of_another_project_is_not_asked_and_the_job_indexes_the_current_one() {
    let scratch = Scratch::new("def-other-root");
    let root = project(&scratch);
    let other = scratch.other_root();
    write(&other, "lib.rs", "fn dispatch() {}\n");
    let source = Instrumented::counting();
    let mut session = served(&scratch, &source);
    index_root(&mut session, &other);
    let result = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], false);
    assert_eq!(candidate_paths(&root, &result), ["src/main.rs"]);
    let jobs = index_jobs(&mut session);
    let started = jobs.last().unwrap();
    let finished = session
        .wait_job(started["job"].as_str().unwrap(), None)
        .unwrap();
    assert_eq!(finished["root"], root.to_str().unwrap());
    let again = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(again["complete"], true);
    assert_eq!(
        candidate_paths(&root, &again),
        ["src/main.rs", "tools/run.py"]
    );
}

/// Writes the cache of `scratch`'s project as a user could: the real
/// entries of the two files that define `dispatch`, with `edit` applied
/// to the map of files first.
fn hand_written_cache(scratch: &Scratch, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let root = project(scratch);
    index_root(&mut scratch.session(), &root);
    let file = scratch.cache_files_in(&scratch.cache()).remove(0);
    let mut cache = scratch.cached();
    let real = cache["files"].as_object().unwrap().clone();
    let mut files = serde_json::Map::new();
    for name in ["src/main.rs", "tools/run.py"] {
        let path = scratch.path(name);
        files.insert(path.clone(), real[&path].clone());
    }
    edit(&mut files);
    cache["files"] = Value::Object(files);
    fs::write(&file, serde_json::to_vec(&cache).unwrap()).unwrap();
}

fn entry(size: u64, symbols: Value) -> Value {
    json!({"mtime": 1_700_000_000_000_000_000_u64, "size": size, "symbols": symbols})
}

fn definition_at(name: &str, offset: u64, line: u64, col: u64) -> Value {
    json!({
        "name": name, "kind": "function", "role": "definition",
        "pos": {"offset": offset, "line": line, "col": col}, "level": 1,
    })
}

#[test]
fn a_cached_candidate_outside_the_root_or_beyond_its_file_or_unreadable_is_left_out() {
    let scratch = Scratch::new("def-hostile-cache");
    hand_written_cache(&scratch, |files| {
        let outside = scratch.other_root().join("evil.rs");
        fs::write(&outside, "fn dispatch() {}\n").unwrap();
        files.insert(
            outside.to_string_lossy().into_owned(),
            entry(17, json!([definition_at("dispatch", 3, 1, 4)])),
        );
        write(&scratch.root(), "src/short.rs", "fn short() {}\n");
        files.insert(
            scratch.path("src/short.rs"),
            entry(14, json!([definition_at("dispatch", 900, 50, 1)])),
        );
        files.insert(
            scratch.path("src/gone.rs"),
            entry(14, json!([definition_at("dispatch", 3, 1, 4)])),
        );
    });
    let mut session = scratch.session();
    let result = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(
        candidate_paths(&scratch.root(), &result),
        ["src/main.rs", "tools/run.py"]
    );
    assert_eq!(result["followed"], false);
    let lines = text_lines(&mut session);
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(!line.contains("evil") && !line.contains("short") && !line.contains("gone"));
    }
}

const HOSTILE: &str = "evil\u{1b}[31m\u{202e}name";

fn assert_clean(what: &str, value: &Value) {
    match value {
        Value::String(text) => {
            // The lines of a document's text are parted by line feeds.
            for c in text.chars().filter(|c| !(what == "doc.text" && *c == '\n')) {
                assert!(
                    !c.is_control()
                        && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}')
                        && !('\u{202a}'..='\u{202e}').contains(&c)
                        && !('\u{2066}'..='\u{2069}').contains(&c),
                    "{what}: U+{:04X} in {text:?}",
                    u32::from(c)
                );
            }
        }
        Value::Array(items) => items.iter().for_each(|v| assert_clean(what, v)),
        Value::Object(map) => map.values().for_each(|v| assert_clean(what, v)),
        _ => {}
    }
}

#[test]
fn a_name_with_an_escape_and_a_bidi_control_reaches_no_id_message_or_text_unsanitised() {
    let scratch = Scratch::new("def-hostile-name");
    hand_written_cache(&scratch, |files| {
        for (name, at) in [("src/main.rs", (3, 1, 4)), ("tools/run.py", (4, 1, 5))] {
            let symbols = files.get_mut(&scratch.path(name)).unwrap()["symbols"]
                .as_array_mut()
                .unwrap();
            symbols.push(definition_at(HOSTILE, at.0, at.1, at.2));
        }
    });
    let mut session = scratch.session();
    // The control: the honest name of the same cache is answered.
    let honest = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(honest["candidates"].as_array().unwrap().len(), 2);

    match session.dispatch("sym.definition", json!({"name": HOSTILE})) {
        Ok(result) => assert_clean("result", &result),
        Err(error) => {
            assert_clean("message", &json!(error.message()));
            assert_clean("data", &json!(error.data("name")));
            assert!(!error.kind().starts_with("rpc."), "{}", error.kind());
        }
    }
    for method in ["doc.info", "doc.text", "session.info", "nav.history"] {
        assert_clean(method, &call(&mut session, method, json!({})));
    }
}
