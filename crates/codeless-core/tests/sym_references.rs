//! `sym.references`: every use of the name under the reader's cursor,
//! as a `results` document that becomes current. It reads the same
//! index and the same open documents as `sym.definition`, and what a
//! cache holds is not trusted.

mod sym_support;

use std::fs;

use codeless_core::Session;
use serde_json::{Value, json};

use sym_support::{Instrumented, MAIN_RS, Scratch, call, finish_index, index_root, project, write};

/// Two more uses of `dispatch` in `src/util.rs`, and two uses of `g`
/// on one line.
const UTIL_RS: &str = "\
fn helper() {
    dispatch(\"a\");
    f(g(), g());
    dispatch(\"b\");
}
";

fn references_project(scratch: &Scratch) -> std::path::PathBuf {
    let root = project(scratch);
    write(&root, "src/util.rs", UTIL_RS);
    root
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn references(session: &mut Session, params: Value) -> Value {
    call(session, "sym.references", params)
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

/// The link targets of the blocks of a result's document, `None` for a
/// block with no link.
fn targets(result: &Value) -> Vec<Option<String>> {
    result["document"]["blocks"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|block| {
            block["spans"][0]["link"]["target"]
                .as_str()
                .map(str::to_owned)
        })
        .collect()
}

#[test]
fn three_call_sites_in_two_files_are_a_list_the_second_entry_of_which_opens_its_call() {
    let scratch = Scratch::new("ref-three");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = references(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["name"], "dispatch");
    assert_eq!(result["complete"], true);
    let tier_one = if cfg!(feature = "tree-sitter") {
        "tree-sitter"
    } else {
        "scopes"
    };
    assert_eq!(result["source"], tier_one);
    assert_eq!(result["document"]["kind"], "results");
    let main = scratch.path("src/main.rs");
    let util = scratch.path("src/util.rs");
    assert_eq!(
        targets(&result),
        [
            Some(format!("{main}:10:5")),
            Some(format!("{util}:2:5")),
            Some(format!("{util}:4:5")),
        ]
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], "results:sym.references:dispatch");
    assert_eq!(info["kind"], "results");
    let lines = text_lines(&mut session);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "src/main.rs:10: dispatch(\"open\");");
    assert_eq!(lines[1], "src/util.rs:2: dispatch(\"a\");");
    assert_eq!(lines[2], "src/util.rs:4: dispatch(\"b\");");

    let followed = call(&mut session, "nav.follow", json!({"link": "l2"}));
    assert_eq!(followed["location"]["path"], util);
    assert_eq!(followed["location"]["pos"]["line"], 2);
    assert_eq!(followed["location"]["pos"]["col"], 5);
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], "results:sym.references:dispatch");
}

#[test]
fn the_reader_s_file_comes_first_then_its_directory_then_the_rest() {
    let scratch = Scratch::new("ref-rank");
    let root = references_project(&scratch);
    write(&root, "tools/use.py", "dispatch(1)\n");
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/util.rs"));
    let result = references(&mut session, json!({"name": "dispatch"}));
    let util = scratch.path("src/util.rs");
    let main = scratch.path("src/main.rs");
    let python = scratch.path("tools/use.py");
    assert_eq!(
        targets(&result),
        [
            Some(format!("{util}:2:5")),
            Some(format!("{util}:4:5")),
            Some(format!("{main}:10:5")),
            Some(format!("{python}:1:1")),
        ]
    );
}

#[test]
fn two_uses_on_one_line_are_two_entries_and_the_definition_line_is_not_one() {
    let scratch = Scratch::new("ref-same-line");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = references(&mut session, json!({"name": "g"}));
    let util = scratch.path("src/util.rs");
    assert_eq!(
        targets(&result),
        [Some(format!("{util}:3:7")), Some(format!("{util}:3:12"))]
    );
    let dispatch = references(&mut session, json!({"name": "dispatch"}));
    let line_one = format!("{}:1:", scratch.path("src/main.rs"));
    assert!(
        targets(&dispatch)
            .iter()
            .flatten()
            .all(|target| !target.starts_with(&line_one)),
        "{dispatch}"
    );
}

#[test]
fn a_name_used_nowhere_is_a_results_document_with_a_notice_and_no_link() {
    let scratch = Scratch::new("ref-none");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = references(&mut session, json!({"name": "zzz"}));
    assert_eq!(targets(&result), [None]);
    assert_eq!(text_lines(&mut session), ["no references to zzz"]);
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["kind"], "results");
    assert_eq!(info["path"], "results:sym.references:zzz");
    assert_eq!(
        call(&mut session, "doc.links", json!({}))["links"],
        json!([])
    );
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], scratch.path("src/main.rs"));
}

#[test]
fn a_single_reference_is_still_a_list_and_is_not_followed() {
    let scratch = Scratch::new("ref-one");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = references(&mut session, json!({"name": "display"}));
    assert_eq!(
        targets(&result),
        [Some(format!("{}:2:5", scratch.path("src/main.rs")))]
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], "results:sym.references:display");
}

#[test]
fn with_the_cursor_on_a_call_the_name_under_it_is_used() {
    let scratch = Scratch::new("ref-cursor");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let call_site = MAIN_RS.rfind("dispatch(\"open\")").unwrap() + 2;
    call(&mut session, "nav.update", json!({ "offset": call_site }));
    let result = references(&mut session, json!({}));
    assert_eq!(result["name"], "dispatch");
    assert_eq!(targets(&result).len(), 3);
}

#[test]
fn a_position_names_the_identifier_there() {
    let scratch = Scratch::new("ref-position");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = references(
        &mut session,
        json!({"path": scratch.path("src/main.rs"), "line": 2, "col": 6}),
    );
    assert_eq!(result["name"], "display");
}

#[test]
fn with_the_cursor_on_whitespace_there_is_no_identifier() {
    let scratch = Scratch::new("ref-blank");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let in_the_indent = MAIN_RS.find("    display").unwrap() + 1;
    call(&mut session, "nav.update", json!({"offset": in_the_indent}));
    let error = session.dispatch("sym.references", json!({})).unwrap_err();
    assert_eq!((error.code(), error.kind()), (1002, "sym.no_identifier"));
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

#[test]
fn with_no_index_it_answers_from_the_open_document_says_so_and_starts_the_index() {
    let scratch = Scratch::new("ref-no-index");
    references_project(&scratch);
    let source = Instrumented::held();
    let mut session = served(&scratch, &source);
    let result = references(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], false);
    assert_eq!(
        targets(&result),
        [Some(format!("{}:10:5", scratch.path("src/main.rs"))), None]
    );
    let lines = text_lines(&mut session);
    assert_eq!(lines[1], "(indexing: there may be more references)");
    source.until_asked();
    let jobs: Vec<Value> = call(&mut session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "sym.index")
        .cloned()
        .collect();
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    source.release();
    session
        .wait_job(jobs[0]["job"].as_str().unwrap(), None)
        .unwrap();
    // The list is a document of no project: ask from the file again.
    call(&mut session, "nav.back", json!({}));
    let again = references(&mut session, json!({"name": "dispatch"}));
    assert_eq!(again["complete"], true);
    assert_eq!(targets(&again).len(), 3);
}

#[test]
fn with_no_index_and_no_reference_the_notice_says_yet_indexing() {
    let scratch = Scratch::new("ref-none-yet");
    references_project(&scratch);
    let source = Instrumented::held();
    let mut session = served(&scratch, &source);
    let result = references(&mut session, json!({"name": "zzz"}));
    assert_eq!(result["complete"], false);
    assert_eq!(
        text_lines(&mut session),
        ["no references to zzz yet (indexing)"]
    );
    source.until_asked();
    finish_index(&mut session, &source);
}

#[test]
fn a_name_with_a_control_character_is_shown_flat_in_the_id_the_notice_and_the_result() {
    let scratch = Scratch::new("ref-hostile");
    let root = references_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = references(&mut session, json!({"name": "evil\u{1b}[31mname"}));
    let shown = result["name"].as_str().unwrap();
    assert!(!shown.contains('\u{1b}'), "{shown:?}");
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], format!("results:sym.references:{shown}"));
    assert!(!text_lines(&mut session)[0].contains('\u{1b}'));
}

#[test]
fn what_a_hand_written_cache_puts_outside_the_project_or_beyond_a_file_is_left_out() {
    let scratch = Scratch::new("ref-cache");
    let root = references_project(&scratch);
    index_root(&mut scratch.session(), &root);
    let outside = scratch.other_root().join("evil.rs");
    fs::write(&outside, "fn x() { dispatch(); }\n").unwrap();
    let file = scratch.cache_files_in(&scratch.cache()).remove(0);
    let mut cache = scratch.cached();
    let reference = |offset: u64, line: u64, col: u64| {
        json!({
            "name": "dispatch", "kind": "function", "role": "reference",
            "pos": {"offset": offset, "line": line, "col": col}, "level": 1,
        })
    };
    let files = cache["files"].as_object_mut().unwrap();
    let stamp = json!({"mtime": 1_700_000_000_000_000_000_u64, "size": 22});
    let mut evil = stamp.clone();
    evil["symbols"] = json!([reference(9, 1, 10)]);
    files.insert(outside.to_string_lossy().into_owned(), evil);
    let mut beyond = stamp;
    beyond["symbols"] = json!([reference(900, 50, 1)]);
    files.insert(scratch.path("src/main.rs"), beyond);
    fs::write(&file, serde_json::to_vec(&cache).unwrap()).unwrap();

    let mut session = scratch.session();
    open(&mut session, &scratch.path("src/util.rs"));
    let result = references(&mut session, json!({"name": "dispatch"}));
    let util = scratch.path("src/util.rs");
    assert!(
        targets(&result)
            .iter()
            .flatten()
            .all(|target| target.starts_with(&util)),
        "{result}"
    );
}
