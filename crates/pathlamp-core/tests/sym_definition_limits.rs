//! `sym.definition` at its edges: how many candidates it reads, when
//! it starts the index, and that no path or position a cache holds
//! takes it out of the project or past the end of a file.

mod sym_support;

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use pathlamp_core::Session;
use pathlamp_text::TextStore;
use proptest::prelude::*;
use serde_json::{Value, json};

use sym_support::{Instrumented, Scratch, call, finish_index, index_root, project, write};

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn definition(session: &mut Session, params: Value) -> Value {
    call(session, "sym.definition", params)
}

fn candidate_paths(result: &Value) -> Vec<String> {
    result["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|c| c["location"]["path"].as_str().unwrap().to_owned())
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

fn index_jobs(session: &mut Session) -> Vec<Value> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "sym.index")
        .cloned()
        .collect()
}

/// Replaces the files of `scratch`'s one cache by `files`.
fn rewrite_cache(scratch: &Scratch, files: serde_json::Map<String, Value>) {
    let file = scratch.cache_files_in(&scratch.cache()).remove(0);
    let mut cache = scratch.cached();
    cache["files"] = Value::Object(files);
    fs::write(&file, serde_json::to_vec(&cache).unwrap()).unwrap();
}

/// A cache entry with one definition of `dispatch` at the position.
fn entry(offset: u64, line: u64, col: u64) -> Value {
    json!({
        "mtime": 1_700_000_000_000_000_000_u64, "size": 17,
        "symbols": [{
            "name": "dispatch", "kind": "function", "role": "definition",
            "pos": {"offset": offset, "line": line, "col": col}, "level": 1,
        }],
    })
}

#[test]
fn of_more_candidates_than_it_reads_the_first_two_hundred_are_listed_and_a_line_counts_the_rest() {
    let scratch = Scratch::new("def-many");
    let root = project(&scratch);
    for n in 0..205 {
        write(&root, &format!("gen/f{n:03}.rs"), "fn many() {}\n");
    }
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = definition(&mut session, json!({"name": "many"}));
    assert_eq!(result["followed"], false);
    let paths = candidate_paths(&result);
    assert_eq!(paths.len(), 200);
    assert_eq!(paths[0], scratch.path("gen/f000.rs"));
    assert_eq!(paths[199], scratch.path("gen/f199.rs"));
    let lines = text_lines(&mut session);
    assert_eq!(lines.len(), 201, "{:?}", lines.last());
    assert_eq!(lines[200], "not listed: 5 more");
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(links["links"].as_array().unwrap().len(), 200);
}

#[test]
fn one_candidate_read_of_more_than_two_hundred_is_listed_not_followed() {
    let scratch = Scratch::new("def-many-gone");
    let root = project(&scratch);
    for n in 0..201 {
        write(&root, &format!("gen/f{n:03}.rs"), "fn many() {}\n");
    }
    let mut session = scratch.session();
    index_root(&mut session, &root);
    for n in 1..200 {
        fs::remove_file(root.join(format!("gen/f{n:03}.rs"))).unwrap();
    }
    open(&mut session, &scratch.path("src/main.rs"));
    let result = definition(&mut session, json!({"name": "many"}));
    assert_eq!(candidate_paths(&result), [scratch.path("gen/f000.rs")]);
    assert_eq!(result["followed"], false);
    assert_eq!(text_lines(&mut session)[1], "not listed: 1 more");
}

#[test]
fn asking_again_while_its_index_job_runs_starts_no_second_job() {
    let scratch = Scratch::new("def-one-job");
    project(&scratch);
    let source = Instrumented::held();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    session.set_job_waker(|| {});
    open(&mut session, &scratch.path("src/main.rs"));
    let _ = session.dispatch("sym.definition", json!({"name": "dispatch"}));
    source.until_asked();
    let _ = session.dispatch("sym.definition", json!({"name": "dispatch"}));
    let jobs = index_jobs(&mut session);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(jobs[0]["state"], "running");
    finish_index(&mut session, &source);
}

#[test]
fn a_session_with_no_loop_and_no_cache_starts_no_job_and_says_not_complete() {
    let scratch = Scratch::new("def-no-loop");
    project(&scratch);
    let mut session = scratch.session();
    let error = session
        .dispatch("sym.definition", json!({"name": "dispatch"}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
    assert_eq!(error.data("complete"), Some(&json!(false)));
    assert_eq!(index_jobs(&mut session), [] as [Value; 0]);
}

#[test]
fn a_path_with_a_percent_sign_is_followed_to_that_file() {
    let scratch = Scratch::new("def-percent");
    let root = project(&scratch);
    write(&root, "lib/a%20b.rs", "fn twice() {}\n");
    write(&root, "lib/a b.rs", "// not this one\n");
    write(&root, "lib/z.rs", "\nfn twice() {}\n");
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &scratch.path("src/main.rs"));
    let result = definition(&mut session, json!({"name": "twice"}));
    assert_eq!(
        candidate_paths(&result),
        [scratch.path("lib/a%20b.rs"), scratch.path("lib/z.rs")]
    );
    let first = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(first["location"]["path"], scratch.path("lib/a%20b.rs"));
    call(&mut session, "nav.back", json!({}));
    let second = call(&mut session, "nav.follow", json!({"link": "l2"}));
    assert_eq!(second["location"]["path"], scratch.path("lib/z.rs"));
    assert_eq!(second["location"]["pos"]["line"], 2);
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_project_is_left_out_and_one_within_it_is_kept() {
    let scratch = Scratch::new("def-symlink");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let outside = scratch.other_root().join("evil.rs");
    fs::write(&outside, "fn dispatch() {}\n").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("src/out.rs")).unwrap();
    std::os::unix::fs::symlink(root.join("src/main.rs"), root.join("src/within.rs")).unwrap();
    std::os::unix::fs::symlink(scratch.other_root(), root.join("away")).unwrap();
    let mut files = serde_json::Map::new();
    files.insert(scratch.path("src/out.rs"), entry(3, 1, 4));
    files.insert(scratch.path("src/within.rs"), entry(3, 1, 4));
    files.insert(scratch.path("away/evil.rs"), entry(3, 1, 4));
    rewrite_cache(&scratch, files);
    let mut session = scratch.session();
    let result = definition(&mut session, json!({"name": "dispatch"}));
    assert_eq!(candidate_paths(&result), [scratch.path("src/within.rs")]);
}

/// A project indexed once, whose cache every case writes again.
fn shared() -> &'static Scratch {
    static SHARED: OnceLock<Scratch> = OnceLock::new();
    SHARED.get_or_init(|| {
        let scratch = Scratch::fixed("def-props");
        let root = project(&scratch);
        write(&root, "src/wide.rs", "// åäö €\nfn dispatch() {}\n");
        fs::write(scratch.other_root().join("evil.rs"), "fn dispatch() {}\n").unwrap();
        index_root(&mut scratch.session(), &root);
        scratch
    })
}

/// The paths a cache could name: files of the project, and everything
/// that is not one.
fn cached_path(scratch: &Scratch, choice: usize) -> String {
    let other = scratch.other_root();
    match choice {
        0 => scratch.path("src/main.rs"),
        1 => scratch.path("src/wide.rs"),
        2 => scratch.path("tools/run.py"),
        3 => scratch.path("src/missing.rs"),
        4 => other.join("evil.rs").to_string_lossy().into_owned(),
        5 => scratch.path("src/../../other/evil.rs"),
        6 => scratch.path("src"),
        7 => scratch.path(""),
        8 => "relative.rs".to_owned(),
        9 => String::new(),
        _ => scratch.path("src/../src/main.rs"),
    }
}

/// A position a cache could hold: any three numbers, or with `true`
/// an offset to which the test finds the line and column itself, when
/// the path leads to a file.
fn position() -> impl Strategy<Value = (u64, u64, u64, bool)> {
    let number = || prop_oneof![0u64..40, any::<u64>()];
    (number(), number(), number(), any::<bool>())
}

fn entry_at(path: &str, (offset, line, col, honest): (u64, u64, u64, bool)) -> Value {
    let found = fs::read(path).ok().filter(|_| honest).and_then(|bytes| {
        let offset = usize::try_from(offset).ok()?;
        TextStore::from_bytes(&bytes).offset_to_pos(offset).ok()
    });
    match found {
        Some(pos) => entry(offset, pos.line as u64, pos.col as u64),
        None => entry(offset, line, col),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn whatever_paths_and_positions_a_cache_holds_every_candidate_is_a_position_of_a_file_of_the_project(
        entries in prop::collection::btree_map(0usize..11, position(), 1..6),
    ) {
        let scratch = shared();
        let files = entries
            .iter()
            .map(|(choice, position)| {
                let path = cached_path(scratch, *choice);
                let entry = entry_at(&path, *position);
                (path, entry)
            })
            .collect();
        rewrite_cache(scratch, files);
        let mut session = scratch.session();
        let root = scratch.root();
        match session.dispatch("sym.definition", json!({"name": "dispatch"})) {
            Err(error) => prop_assert_eq!(error.kind(), "sym.not_found"),
            Ok(result) => {
                for candidate in result["candidates"].as_array().unwrap() {
                    let at = &candidate["location"];
                    let path = Path::new(at["path"].as_str().unwrap());
                    let real = fs::canonicalize(path).unwrap();
                    prop_assert!(real.starts_with(&root), "{}", real.display());
                    let text = TextStore::from_bytes(&fs::read(&real).unwrap());
                    let offset = usize::try_from(at["pos"]["offset"].as_u64().unwrap()).unwrap();
                    let pos = text.offset_to_pos(offset).unwrap();
                    prop_assert_eq!(
                        (json!(pos.line), json!(pos.col)),
                        (at["pos"]["line"].clone(), at["pos"]["col"].clone())
                    );
                }
            }
        }
    }
}
