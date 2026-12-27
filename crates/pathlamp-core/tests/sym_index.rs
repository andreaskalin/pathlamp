//! `sym.index`, the job that indexes a project's symbols and caches
//! them, and `sym.search`, which finds definitions by name.

mod sym_support;

use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use pathlamp_core::Session;
use serde_json::{Value, json};

use sym_support::{
    Instrumented, MAIN_RS, PROJECT_SYMBOLS, Scratch, WRITTEN, call, found, index, index_root,
    project, write, write_at,
};

fn search(session: &mut Session, params: Value) -> Value {
    call(session, "sym.search", params)
}

#[test]
fn the_first_index_of_the_project_reads_its_four_walked_files() {
    let scratch = Scratch::new("first");
    let root = project(&scratch);
    let mut session = scratch.session();
    assert_eq!(
        index_root(&mut session, &root),
        json!({
            "root": root.to_str().unwrap(),
            "files": 4,
            "symbols": PROJECT_SYMBOLS,
            "cached": 0,
        })
    );
}

#[test]
fn a_second_index_takes_every_file_from_the_cache_which_has_four_entries() {
    let scratch = Scratch::new("second");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let source = Instrumented::counting();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let result = index_root(&mut session, &root);
    assert_eq!(result["files"], 4);
    assert_eq!(result["cached"], 4);
    assert_eq!(result["symbols"], PROJECT_SYMBOLS);
    assert_eq!(source.extracted(), 0, "no file was read");

    let cached = scratch.cached();
    assert_eq!(cached["root"], root.to_str().unwrap());
    let files = cached["files"].as_object().unwrap();
    let mut names: Vec<&str> = files.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            scratch.path("notes.txt"),
            scratch.path("server.go"),
            scratch.path("src/main.rs"),
            scratch.path("tools/run.py"),
        ]
    );
    for (path, file) in files {
        assert_eq!(
            file["mtime"],
            WRITTEN * 1_000_000_000,
            "{path}: nanoseconds"
        );
        assert_eq!(
            file["size"],
            fs::metadata(path).unwrap().len(),
            "{path}: bytes"
        );
        assert!(file["symbols"].is_array(), "{path}");
    }
    assert_eq!(files[&scratch.path("notes.txt")]["symbols"], json!([]));
    assert_eq!(
        files[&scratch.path("src/main.rs")]["symbols"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn sym_search_finds_both_definitions_of_dispatch_with_their_paths() {
    let scratch = Scratch::new("search");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let result = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], true);
    assert_eq!(
        found(&root, &result),
        [
            "src/main.rs:1 function dispatch",
            "tools/run.py:1 function dispatch"
        ]
    );
    assert_eq!(
        result["symbols"][0],
        json!({
            "name": "dispatch",
            "kind": "function",
            "level": 1,
            "location": {
                "path": scratch.path("src/main.rs"),
                "pos": {"offset": 3, "line": 1, "col": 4},
            },
        })
    );
}

#[test]
fn a_prefix_search_finds_every_definition_that_starts_with_the_name() {
    let scratch = Scratch::new("prefix");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let result = search(&mut session, json!({"name": "dis", "match": "prefix"}));
    assert_eq!(result["complete"], true);
    assert_eq!(
        found(&root, &result),
        [
            "tools/run.py:5 function discard",
            "src/main.rs:1 function dispatch",
            "tools/run.py:1 function dispatch",
            "src/main.rs:5 function display",
        ]
    );
    let exact = search(&mut session, json!({"name": "dis", "match": "exact"}));
    assert_eq!(
        exact,
        json!({"symbols": [], "complete": true, "source": "none"})
    );
}

#[test]
fn a_name_nothing_defines_is_an_empty_list_and_no_error() {
    let scratch = Scratch::new("nothing");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    assert_eq!(
        search(&mut session, json!({"name": "zzz"})),
        json!({"symbols": [], "complete": true, "source": "none"})
    );
    assert_eq!(
        search(&mut session, json!({"name": "handle"}))["symbols"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "a reference is no definition: `handle` is called once and defined once"
    );
}

#[test]
fn sym_search_stops_at_its_limit_which_is_a_hundred_by_default() {
    let scratch = Scratch::new("limit");
    let root = scratch.root();
    let many: String = (0..120)
        .map(|i| format!("fn item{i:03}() {{}}\n"))
        .collect();
    write(&root, "many.rs", &many);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let all = json!({"name": "item", "match": "prefix"});
    assert_eq!(
        search(&mut session, all)["symbols"]
            .as_array()
            .unwrap()
            .len(),
        100
    );
    let two = search(
        &mut session,
        json!({"name": "item", "match": "prefix", "limit": 2}),
    );
    assert_eq!(
        found(&root, &two),
        ["many.rs:1 function item000", "many.rs:2 function item001"]
    );
}

#[test]
fn sym_search_needs_a_name_and_a_known_way_to_match() {
    let mut session = Session::new();
    session.set_cache_dir(None);
    assert_eq!(
        session
            .dispatch("sym.search", json!({}))
            .unwrap_err()
            .code(),
        -32602
    );
    let error = session
        .dispatch("sym.search", json!({"name": "x", "match": "fuzzy"}))
        .unwrap_err();
    assert_eq!(error.code(), -32602);
}

#[test]
fn sym_index_returns_a_job_handle_at_once_and_the_job_runs_until_its_files_are_read() {
    let scratch = Scratch::new("running");
    let root = project(&scratch);
    let source = Instrumented::held();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let handle = call(
        &mut session,
        "sym.index",
        json!({"path": root.to_str().unwrap()}),
    );
    assert_eq!(handle, json!({"job": "j1", "state": "running"}));
    source.until_asked();
    let status = call(&mut session, "job.status", json!({"job": "j1"}));
    assert_eq!(status["state"], "running");
    assert_eq!(status["command"], "sym.index");

    let during = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(
        during,
        json!({"symbols": [], "complete": false, "source": "none"})
    );

    source.release();
    let result = session.wait_job("j1", None).unwrap();
    assert_eq!(result["files"], 4);
    let after = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(after["complete"], true);
    assert_eq!(after["symbols"].as_array().unwrap().len(), 2);
}

#[test]
fn while_a_second_index_runs_the_search_answers_from_the_first_and_says_incomplete() {
    let scratch = Scratch::new("reindex");
    let root = project(&scratch);
    let source = Instrumented::held();
    source.release();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    index_root(&mut session, &root);
    let handle = call(
        &mut session,
        "sym.index",
        json!({"path": root.to_str().unwrap(), "rebuild": true}),
    );
    let during = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(during["complete"], false);
    assert_eq!(during["symbols"].as_array().unwrap().len(), 2);
    session
        .wait_job(handle["job"].as_str().unwrap(), None)
        .unwrap();
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"}))["complete"],
        true
    );
}

/// Sixty files of one function each.
fn sixty(scratch: &Scratch) -> std::path::PathBuf {
    let root = scratch.root();
    for i in 0..60 {
        write(
            &root,
            &format!("f{i:02}.rs"),
            &format!("fn f{i:02}() {{}}\n"),
        );
    }
    root
}

#[test]
fn every_fifty_files_the_job_says_how_far_it_is_before_it_finishes() {
    let scratch = Scratch::new("progress");
    let root = sixty(&scratch);
    let mut session = scratch.session();
    let events = session.registry().bus().subscribe("sym.*");
    let result = index_root(&mut session, &root);
    assert_eq!(result["files"], 60);
    let events: Vec<_> = events.try_iter().collect();
    let names: Vec<&str> = events.iter().map(|event| event.name.as_str()).collect();
    assert_eq!(names, ["sym.progressed", "sym.finished"]);
    assert_eq!(
        events[0].data,
        json!({"job": "j1", "progress": {"files": 50, "symbols": 50}})
    );
    assert_eq!(events[1].data["job"], "j1");
    assert_eq!(events[1].data["command"], "sym.index");
    assert_eq!(events[1].data["state"], "done");
    assert_eq!(events[1].data["result"], result);
}

#[test]
fn progress_counts_the_files_taken_from_the_cache_too() {
    let scratch = Scratch::new("progress-cached");
    let root = sixty(&scratch);
    index_root(&mut scratch.session(), &root);
    let mut session = scratch.session();
    let events = session.registry().bus().subscribe("sym.progressed");
    assert_eq!(index_root(&mut session, &root)["cached"], 60);
    let progress: Vec<Value> = events.try_iter().map(|event| event.data).collect();
    assert_eq!(
        progress,
        [json!({"job": "j1", "progress": {"files": 50, "symbols": 50}})]
    );
}

#[test]
fn a_cancelled_index_stops_between_files_writes_no_cache_and_installs_nothing() {
    let scratch = Scratch::new("cancel");
    let root = project(&scratch);
    let source = Instrumented::held();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    call(
        &mut session,
        "sym.index",
        json!({"path": root.to_str().unwrap()}),
    );
    source.until_asked();
    let cancelled = call(&mut session, "job.cancel", json!({"job": "j1"}));
    assert_eq!(cancelled["state"], "cancelled");
    source.release();
    wakes
        .recv_timeout(Duration::from_secs(20))
        .expect("the worker ends once it sees the cancellation");
    session.collect_jobs();
    assert_eq!(source.extracted(), 1, "no file after the one in hand");
    assert_eq!(
        scratch.cache_files_in(&scratch.cache()),
        [] as [std::path::PathBuf; 0]
    );
    assert_eq!(
        call(&mut session, "job.status", json!({"job": "j1"}))["state"],
        "cancelled"
    );
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"})),
        json!({"symbols": [], "complete": false, "source": "none"})
    );
}

#[test]
fn starting_a_second_index_cancels_the_one_that_runs() {
    let scratch = Scratch::new("supersede");
    let root = project(&scratch);
    let source = Instrumented::held();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let path = json!({"path": root.to_str().unwrap()});
    call(&mut session, "sym.index", path.clone());
    source.until_asked();
    let second = call(&mut session, "sym.index", path);
    assert_eq!(second["job"], "j2");
    assert_eq!(
        call(&mut session, "job.status", json!({"job": "j1"}))["state"],
        "cancelled"
    );
    source.release();
    assert_eq!(session.wait_job("j2", None).unwrap()["files"], 4);
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"}))["complete"],
        true
    );
}

#[test]
fn after_one_file_changed_only_that_file_is_read_again() {
    let scratch = Scratch::new("modified");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let before = scratch.cached();

    let changed = MAIN_RS.replace("fn display", "fn dismiss");
    write_at(&root, "src/main.rs", &changed, WRITTEN + 60);
    let source = Instrumented::counting();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let result = index_root(&mut session, &root);
    assert_eq!(source.extracted(), 1, "one file was read");
    assert_eq!(result["files"], 4);
    assert_eq!(result["cached"], 3);
    assert_eq!(result["symbols"], PROJECT_SYMBOLS);

    let found_now = found(
        &root,
        &search(&mut session, json!({"name": "dis", "match": "prefix"})),
    );
    assert_eq!(
        found_now,
        [
            "tools/run.py:5 function discard",
            "src/main.rs:5 function dismiss",
            "src/main.rs:1 function dispatch",
            "tools/run.py:1 function dispatch",
        ]
    );
    let after = scratch.cached();
    for file in ["notes.txt", "server.go", "tools/run.py"] {
        let path = scratch.path(file);
        assert_eq!(after["files"][&path], before["files"][&path], "{file}");
    }
    let main = scratch.path("src/main.rs");
    assert_ne!(after["files"][&main], before["files"][&main]);
    assert_eq!(
        after["files"][&main]["mtime"],
        (WRITTEN + 60) * 1_000_000_000
    );
}

#[test]
fn a_file_of_another_size_at_the_same_time_is_read_again() {
    let scratch = Scratch::new("resized");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    write(&root, "src/main.rs", &format!("{MAIN_RS}fn added() {{}}\n"));
    assert_eq!(index_root(&mut session, &root)["cached"], 3);
    assert_eq!(
        found(&root, &search(&mut session, json!({"name": "added"}))),
        ["src/main.rs:12 function added"]
    );
}

#[test]
fn a_removed_file_leaves_the_index_and_a_new_one_enters_it() {
    let scratch = Scratch::new("removed");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    fs::remove_file(root.join("tools/run.py")).unwrap();
    write(&root, "lib/extra.rs", "fn dispatch() {}\n");
    let result = index_root(&mut session, &root);
    assert_eq!(result["files"], 4);
    assert_eq!(result["cached"], 3);
    assert_eq!(
        found(&root, &search(&mut session, json!({"name": "dispatch"}))),
        [
            "lib/extra.rs:1 function dispatch",
            "src/main.rs:1 function dispatch"
        ]
    );
    let cached = scratch.cached();
    assert!(cached["files"].get(scratch.path("tools/run.py")).is_none());
}

/// The project with a fifth walked file, `zz.rs`, last in the root
/// directory: the walk has listed that directory, and so the file,
/// by the time it gives `server.go`, the first file with a language.
fn project_with_a_last_file(scratch: &Scratch) -> std::path::PathBuf {
    let root = project(scratch);
    write(&root, "zz.rs", "fn zz() {}\n");
    root
}

/// A source that runs `spoil` while `server.go` is being read:
/// `zz.rs` is walked after that, and not yet read.
fn spoiling(spoil: impl FnOnce() + Send + 'static) -> std::sync::Arc<Instrumented> {
    let source = Instrumented::counting();
    source.at_first(spoil);
    source
}

/// What a job that could not read `zz.rs` must have left: the file
/// counted, and in neither the index's cache nor its symbols.
fn assert_the_last_file_was_left_out(scratch: &Scratch, result: &Value) {
    assert_eq!(result["files"], 5, "it was walked");
    assert_eq!(result["cached"], 0);
    assert_eq!(result["symbols"], PROJECT_SYMBOLS);
    let cached = scratch.cached();
    let files = cached["files"].as_object().unwrap();
    assert_eq!(files.len(), 4, "{:?}", files.keys().collect::<Vec<_>>());
    assert!(files.get(&scratch.path("zz.rs")).is_none());
}

/// Puts a directory where the file was: it can be asked about and not
/// read, on every system.
fn make_unreadable(file: &std::path::Path) {
    fs::remove_file(file).unwrap();
    fs::create_dir(file).unwrap();
}

#[test]
fn a_file_that_cannot_be_read_has_no_entry_and_is_tried_again() {
    let scratch = Scratch::new("unreadable");
    let root = project_with_a_last_file(&scratch);
    let last = root.join("zz.rs");
    let mut session = scratch.session();
    let spoiled = last.clone();
    session.set_symbol_source(spoiling(move || make_unreadable(&spoiled)));
    let result = index_root(&mut session, &root);
    assert_the_last_file_was_left_out(&scratch, &result);

    fs::remove_dir(&last).unwrap();
    write(&root, "zz.rs", "fn zz() {}\n");
    let source = Instrumented::counting();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let again = index_root(&mut session, &root);
    assert_eq!(again["files"], 5);
    assert_eq!(again["cached"], 4);
    assert_eq!(again["symbols"], PROJECT_SYMBOLS + 1);
    assert_eq!(source.extracted(), 1, "only the file left out is read");
    assert_eq!(
        found(&root, &search(&mut session, json!({"name": "zz"}))),
        ["zz.rs:1 function zz"]
    );
}

#[test]
fn a_file_that_vanished_after_the_walk_listed_it_is_counted_and_has_no_entry() {
    let scratch = Scratch::new("vanished");
    let root = project_with_a_last_file(&scratch);
    let last = root.join("zz.rs");
    let mut session = scratch.session();
    session.set_symbol_source(spoiling(move || fs::remove_file(last).unwrap()));
    let result = index_root(&mut session, &root);
    assert_the_last_file_was_left_out(&scratch, &result);
    assert_eq!(index_root(&mut scratch.session(), &root)["files"], 4);
}

#[test]
fn a_file_left_out_is_not_in_the_sessions_index_and_is_read_when_it_can_be() {
    let scratch = Scratch::new("unreadable-session");
    let root = project_with_a_last_file(&scratch);
    let last = root.join("zz.rs");
    let spoiled = last.clone();
    let mut session = scratch.session();
    session.set_symbol_source(spoiling(move || make_unreadable(&spoiled)));
    index_root(&mut session, &root);
    assert_eq!(
        search(&mut session, json!({"name": "zz"})),
        json!({"symbols": [], "complete": true, "source": "none"})
    );
    // Readable again: the session's own index has nothing to take it
    // from, so it is read.
    fs::remove_dir(&last).unwrap();
    write(&root, "zz.rs", "fn zz() {}\n");
    let again = index_root(&mut session, &root);
    assert_eq!(again["files"], 5);
    assert_eq!(again["cached"], 4);
    assert_eq!(
        found(&root, &search(&mut session, json!({"name": "zz"}))),
        ["zz.rs:1 function zz"]
    );
}

#[test]
fn a_cache_of_another_source_is_ignored_and_rebuilt() {
    let scratch = Scratch::new("other-source");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let file = scratch.cache_files_in(&scratch.cache()).remove(0);
    let written = scratch.cached();
    let source = written["source"].as_str().unwrap();
    let text = fs::read_to_string(&file).unwrap();
    let edited = text.replacen(source, "scopes/0.0.0/an-older-extractor", 1);
    assert_ne!(edited, text);
    fs::write(&file, edited).unwrap();

    let result = index_root(&mut scratch.session(), &root);
    assert_eq!(result["files"], 4);
    assert_eq!(result["cached"], 0);
    assert_eq!(scratch.cached(), written, "written again, as it was");
}

#[test]
fn rebuild_ignores_a_valid_cache_and_writes_it_again() {
    let scratch = Scratch::new("rebuild");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let written = scratch.cached();
    let source = Instrumented::counting();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    let path = root.to_str().unwrap();
    let result = index(&mut session, json!({"path": path, "rebuild": true}));
    assert_eq!(result["cached"], 0);
    assert_eq!(result["files"], 4);
    assert_eq!(source.extracted(), 3, "the three files with a language");
    assert_eq!(scratch.cached(), written);
    let again = index(&mut session, json!({"path": path, "rebuild": true}));
    assert_eq!(again["cached"], 0, "nor the session's own index");
    assert_eq!(index(&mut session, json!({"path": path}))["cached"], 4);
}

#[test]
fn a_damaged_cache_is_rebuilt() {
    let scratch = Scratch::new("damaged");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let written = scratch.cached();
    let file = scratch.cache_files_in(&scratch.cache()).remove(0);
    fs::write(&file, "{\"version\":1,").unwrap();
    assert_eq!(index_root(&mut scratch.session(), &root)["cached"], 0);
    assert_eq!(scratch.cached(), written);
}

#[test]
fn with_no_index_an_open_files_definitions_are_found_and_the_answer_is_incomplete() {
    let scratch = Scratch::new("open");
    project(&scratch);
    let root = scratch.root();
    let mut session = scratch.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/main.rs")}),
    );
    let before = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(
        before,
        json!({"symbols": [], "complete": false, "source": "none"}),
        "nothing until the document's symbols are extracted"
    );
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let result = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], false);
    assert_eq!(found(&root, &result), ["src/main.rs:1 function dispatch"]);
    let prefix = search(&mut session, json!({"name": "d", "match": "prefix"}));
    assert_eq!(
        found(&root, &prefix),
        [
            "src/main.rs:1 function dispatch",
            "src/main.rs:5 function display"
        ]
    );
    assert_eq!(
        scratch.cache_files_in(&scratch.cache()).len(),
        0,
        "no index ran"
    );
}

#[test]
fn an_open_file_that_is_also_indexed_is_found_once_and_as_it_is_open() {
    let scratch = Scratch::new("open-indexed");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    // The file changes after the index, and is opened as it is now.
    write_at(&root, "src/main.rs", "\n\nfn dispatch() {}\n", WRITTEN + 60);
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/main.rs")}),
    );
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let result = search(&mut session, json!({"name": "dis", "match": "prefix"}));
    assert_eq!(result["complete"], true);
    assert_eq!(
        found(&root, &result),
        [
            "tools/run.py:5 function discard",
            "src/main.rs:3 function dispatch",
            "tools/run.py:1 function dispatch",
        ]
    );
}

#[test]
fn a_session_with_no_index_answers_from_the_cache_of_the_current_documents_project() {
    let scratch = Scratch::new("from-cache");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let source = Instrumented::counting();
    let mut session = scratch.session();
    session.set_symbol_source(source.clone());
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("tools/run.py")}),
    );
    let result = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], true);
    assert_eq!(
        found(&root, &result),
        [
            "src/main.rs:1 function dispatch",
            "tools/run.py:1 function dispatch"
        ]
    );
    assert_eq!(source.extracted(), 0, "the cache was read, no file");
}

#[test]
fn a_session_with_a_main_loop_never_reads_the_cache_to_answer_a_search() {
    let scratch = Scratch::new("looped");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let mut session = scratch.session();
    // What a main loop does when it takes a session: reading a cache
    // of any size in a command would hold the loop up.
    session.set_job_waker(|| {});
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("tools/run.py")}),
    );
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"})),
        json!({"symbols": [], "complete": false, "source": "none"})
    );
    assert_eq!(
        index(&mut session, json!({}))["cached"],
        4,
        "the job reads it"
    );
    let result = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], true);
    assert_eq!(result["symbols"].as_array().unwrap().len(), 2);
}

#[test]
fn without_a_path_the_project_of_the_current_document_is_indexed() {
    let scratch = Scratch::new("default-root");
    let root = project(&scratch);
    let mut session = scratch.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("tools/run.py")}),
    );
    let result = index(&mut session, json!({}));
    assert_eq!(result["root"], root.to_str().unwrap());
    assert_eq!(result["files"], 4);
}

#[test]
fn a_path_names_the_directory_to_index_and_a_second_root_replaces_the_first() {
    let scratch = Scratch::new("subdirectory");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let tools = root.join("tools");
    let result = index_root(&mut session, &tools);
    assert_eq!(result["root"], tools.to_str().unwrap());
    assert_eq!(result["files"], 1);
    assert_eq!(result["cached"], 0, "another root, another cache");
    assert_eq!(scratch.cache_files_in(&scratch.cache()).len(), 2);
    // The current document's project is the whole tree, which the
    // session's index is no longer of.
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"})),
        json!({"symbols": [], "complete": false, "source": "none"})
    );
}

/// A second project beside the first, defining `dispatch` and `other`.
fn other_project(scratch: &Scratch) -> std::path::PathBuf {
    let other = scratch.other_root();
    write(&other, "lib.rs", "fn dispatch() {}\n\nfn other() {}\n");
    other
}

#[test]
fn an_index_of_another_root_than_the_current_documents_is_not_searched() {
    let scratch = Scratch::new("other-root");
    let root = project(&scratch);
    let other = other_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"}))["complete"],
        true
    );

    let lib = other.join("lib.rs").to_string_lossy().into_owned();
    call(&mut session, "doc.open", json!({ "path": lib }));
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"})),
        json!({"symbols": [], "complete": false, "source": "none"}),
        "the index is of the first project, the document of the second"
    );
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let opened = search(&mut session, json!({"name": "", "match": "prefix"}));
    assert_eq!(opened["complete"], false);
    assert_eq!(
        found(&other, &opened),
        ["lib.rs:1 function dispatch", "lib.rs:3 function other"],
        "the open document's own definitions, and nothing of the other project"
    );

    // Back in the first project its index answers again, and the open
    // document of the second is still found.
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("notes.txt")}),
    );
    let back = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(back["complete"], true);
    assert_eq!(back["symbols"].as_array().unwrap().len(), 3);
}

#[test]
fn indexing_the_second_project_makes_its_search_complete_and_the_firsts_not() {
    let scratch = Scratch::new("second-root");
    let root = project(&scratch);
    let other = other_project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let lib = other.join("lib.rs").to_string_lossy().into_owned();
    call(&mut session, "doc.open", json!({ "path": lib }));
    assert_eq!(
        index(&mut session, json!({}))["root"],
        other.to_str().unwrap()
    );
    let result = search(&mut session, json!({"name": "dispatch"}));
    assert_eq!(result["complete"], true);
    assert_eq!(found(&other, &result), ["lib.rs:1 function dispatch"]);

    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("notes.txt")}),
    );
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"})),
        json!({"symbols": [], "complete": false, "source": "none"})
    );
}

#[test]
fn a_relative_path_and_a_link_name_the_same_root_as_the_canonical_path() {
    let scratch = Scratch::new("canonical");
    let root = project(&scratch);
    let mut session = scratch.session();
    let dotted = root.join("src").join("..");
    let result = index_root(&mut session, &dotted);
    assert_eq!(result["root"], root.to_str().unwrap());
    assert_eq!(index_root(&mut session, &root)["cached"], 4);
    assert_eq!(scratch.cache_files_in(&scratch.cache()).len(), 1);
}

#[test]
fn a_path_that_is_missing_is_1001_and_one_that_is_a_file_1003() {
    let scratch = Scratch::new("bad-path");
    project(&scratch);
    let mut session = scratch.session();
    let missing = session
        .dispatch("sym.index", json!({"path": scratch.path("nowhere")}))
        .unwrap_err();
    assert_eq!(
        (missing.code(), missing.kind()),
        (1001, "sym.root_not_found")
    );
    let file = session
        .dispatch("sym.index", json!({"path": scratch.path("notes.txt")}))
        .unwrap_err();
    assert_eq!((file.code(), file.kind()), (1003, "sym.not_a_directory"));
    assert_eq!(
        call(&mut session, "job.list", json!({}))["jobs"],
        json!([]),
        "no job was started"
    );
}

#[test]
fn a_path_that_cannot_be_looked_up_at_all_is_1003_unreadable() {
    let scratch = Scratch::new("unreadable-path");
    let mut session = scratch.session();
    // No system has a path with a NUL in it: looking it up fails, and
    // not because nothing is there.
    let path = format!("{}\0", scratch.path("src"));
    let error = session
        .dispatch("sym.index", json!({ "path": path }))
        .unwrap_err();
    assert_eq!((error.code(), error.kind()), (1003, "sym.unreadable"));
    assert_eq!(error.data("path"), Some(&json!(path)));
    assert_eq!(call(&mut session, "job.list", json!({}))["jobs"], json!([]));
}

#[test]
fn without_a_cache_directory_the_index_works_and_the_session_keeps_it() {
    let scratch = Scratch::new("no-cache");
    let root = project(&scratch);
    let mut session = scratch.session_caching(None);
    assert_eq!(index_root(&mut session, &root)["cached"], 0);
    assert_eq!(index_root(&mut session, &root)["cached"], 4);
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"}))["symbols"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_cache_directory_that_cannot_be_written_does_not_fail_the_index() {
    let scratch = Scratch::new("blocked-cache");
    let root = project(&scratch);
    let blocked = scratch.cache_named("blocked");
    fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    fs::write(&blocked, "a file where the directory belongs").unwrap();
    let mut session = scratch.session_caching(Some(blocked));
    assert_eq!(index_root(&mut session, &root)["files"], 4);
    assert_eq!(
        search(&mut session, json!({"name": "dispatch"}))["complete"],
        true
    );
}

#[test]
fn a_line_too_long_to_highlight_is_skipped_as_the_outline_skips_it() {
    let scratch = Scratch::new("guarded");
    let root = scratch.root();
    let long = format!("fn long() {{ let _ = \"{}\"; }}\n", "x".repeat(30_000));
    write(
        &root,
        "wide.rs",
        &format!("fn before() {{}}\n{long}fn after() {{}}\n"),
    );
    let mut session = scratch.session();
    assert_eq!(index_root(&mut session, &root)["symbols"], 2);
    let indexed = search(&mut session, json!({"name": "", "match": "prefix"}));
    assert_eq!(
        found(&root, &indexed),
        ["wide.rs:3 function after", "wide.rs:1 function before"]
    );
    let outline = call(
        &mut session,
        "sym.outline",
        json!({"path": scratch.path("wide.rs")}),
    );
    let mut outlined = outline["symbols"].as_array().unwrap().clone();
    outlined.sort_by_key(|symbol| symbol["name"].as_str().unwrap().to_owned());
    assert_eq!(indexed["symbols"], Value::Array(outlined));
}

/// A file whose second function is on a line of some 300 bytes.
fn wide(scratch: &Scratch) -> std::path::PathBuf {
    let root = scratch.root();
    let long = format!("fn long() {{ let _ = \"{}\"; }}\n", "x".repeat(300));
    write(&root, "wide.rs", &format!("fn before() {{}}\n{long}"));
    root
}

fn set_threshold(session: &mut Session, bytes: u64) {
    call(
        session,
        "config.set",
        json!({"name": "source.long_line_threshold", "value": bytes}),
    );
}

#[test]
fn another_long_line_threshold_reads_every_file_again_whatever_the_cache_holds() {
    let scratch = Scratch::new("threshold");
    let root = wide(&scratch);
    let all = json!({"name": "", "match": "prefix"});
    let mut first = scratch.session();
    assert_eq!(index_root(&mut first, &root)["symbols"], 2);
    assert_eq!(
        found(&root, &search(&mut first, all.clone())),
        ["wide.rs:1 function before", "wide.rs:2 function long"]
    );

    // Another process, with a threshold the second line is over.
    let mut second = scratch.session();
    set_threshold(&mut second, 100);
    let result = index_root(&mut second, &root);
    assert_eq!(result["cached"], 0, "the cache is of another threshold");
    assert_eq!(result["symbols"], 1);
    assert_eq!(
        found(&root, &search(&mut second, all.clone())),
        ["wide.rs:1 function before"]
    );
    assert_eq!(index_root(&mut second, &root)["cached"], 1);

    // And back: the first threshold's cache was replaced.
    assert_eq!(index_root(&mut scratch.session(), &root)["cached"], 0);
}

#[test]
fn a_threshold_changed_in_the_session_reads_every_file_again() {
    let scratch = Scratch::new("threshold-session");
    let root = wide(&scratch);
    let mut session = scratch.session_caching(None);
    assert_eq!(index_root(&mut session, &root)["symbols"], 2);
    set_threshold(&mut session, 100);
    let result = index_root(&mut session, &root);
    assert_eq!(
        result["cached"], 0,
        "the session's index is of another threshold"
    );
    assert_eq!(result["symbols"], 1);
    assert_eq!(index_root(&mut session, &root)["cached"], 1);
}

#[test]
fn run_sym_search_reads_the_cache_of_the_threshold_in_effect_only() {
    let scratch = Scratch::new("threshold-search");
    let root = wide(&scratch);
    index_root(&mut scratch.session(), &root);
    let mut session = scratch.session();
    set_threshold(&mut session, 100);
    assert_eq!(
        search(&mut session, json!({"name": "before"})),
        json!({"symbols": [], "complete": false, "source": "none"}),
        "a cache of another threshold is no cache"
    );
    let mut same = scratch.session();
    assert_eq!(
        search(&mut same, json!({"name": "before"}))["complete"],
        true
    );
}

#[test]
fn the_index_of_a_file_is_the_outline_of_the_same_file() {
    let fixtures =
        fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/code")).unwrap();
    let scratch = Scratch::new("outline");
    let mut session = scratch.session();
    index_root(&mut session, &fixtures);
    let cached = scratch.cached();
    for file in [
        "symbols.rs",
        "symbols.py",
        "symbols.go",
        "symbols.toml",
        "hello.kt",
    ] {
        let path = fixtures.join(file).to_string_lossy().into_owned();
        let outline = call(&mut session, "sym.outline", json!({ "path": path }));
        let outlined: Vec<(&str, u64)> = outline["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s["name"].as_str().unwrap(),
                    s["location"]["pos"]["offset"].as_u64().unwrap(),
                )
            })
            .collect();
        let indexed: Vec<(&str, u64)> = cached["files"][&path]["symbols"]
            .as_array()
            .unwrap_or_else(|| panic!("{file} is not in the cache"))
            .iter()
            .filter(|s| s["role"] == "definition")
            .map(|s| {
                (
                    s["name"].as_str().unwrap(),
                    s["pos"]["offset"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(indexed, outlined, "{file}");
    }
}

/// The source the build reads Rust, Python and Go with.
const CHOSEN: &str = if cfg!(feature = "tree-sitter") {
    "tree-sitter"
} else {
    "scopes"
};

#[test]
fn the_cache_is_of_the_second_version_and_each_file_names_the_source_that_read_it() {
    let scratch = Scratch::new("per-file-source");
    let root = project(&scratch);
    write(&root, "tools/shapes.jl", "function norm(p)\n    p\nend\n");
    index_root(&mut scratch.session(), &root);
    let cached = scratch.cached();
    assert_eq!(cached["version"], 2);
    let files = &cached["files"];
    for file in ["src/main.rs", "tools/run.py", "server.go"] {
        assert_eq!(files[&scratch.path(file)]["source"], CHOSEN, "{file}");
    }
    assert_eq!(
        files[&scratch.path("tools/shapes.jl")]["source"],
        "scopes",
        "no grammar for Julia"
    );
    assert!(
        files[&scratch.path("notes.txt")].get("source").is_none(),
        "no source reads a text file"
    );
}

#[cfg(feature = "tree-sitter")]
mod with_tree_sitter {
    use std::sync::Arc;

    use pathlamp_index::{ScopeSource, SymbolSource};

    use super::*;

    /// A session that reads with the scope tier alone, as a build
    /// without the feature does.
    fn without_the_feature(scratch: &Scratch) -> Session {
        let mut session = scratch.session();
        session.set_symbol_source(Arc::new(ScopeSource::shipped()) as Arc<dyn SymbolSource>);
        session
    }

    #[test]
    fn a_cache_written_without_the_feature_is_rebuilt_with_it_and_the_other_way_round() {
        let scratch = Scratch::new("feature-switch");
        let root = project(&scratch);
        index_root(&mut without_the_feature(&scratch), &root);
        let scoped = scratch.cached();
        assert_eq!(
            scoped["files"][&scratch.path("src/main.rs")]["source"],
            "scopes"
        );

        let with = index_root(&mut scratch.session(), &root);
        assert_eq!(with["cached"], 0, "{with}");
        let chosen = scratch.cached();
        assert_ne!(chosen["source"], scoped["source"]);
        assert_eq!(
            chosen["files"][&scratch.path("src/main.rs")]["source"],
            "tree-sitter"
        );
        assert_eq!(index_root(&mut scratch.session(), &root)["cached"], 4);

        let without = index_root(&mut without_the_feature(&scratch), &root);
        assert_eq!(without["cached"], 0, "{without}");
        assert_eq!(scratch.cached(), scoped, "written again, as it was");
    }

    /// Rust's `impl` blocks are no definitions of their type (P80).
    #[test]
    fn the_definition_of_a_type_with_impl_blocks_is_its_struct_alone() {
        let scratch = Scratch::new("impls");
        let root = scratch.root();
        let text = fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/code/impls.rs"
        ))
        .unwrap();
        write(&root, "impls.rs", &text);
        let mut session = scratch.session();
        index_root(&mut session, &root);
        let found = call(&mut session, "sym.definition", json!({"name": "Point"}));
        assert_eq!(found["followed"], true, "{found}");
        let candidates = found["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{found}");
        assert_eq!(candidates[0]["kind"], "class");
        let offset = candidates[0]["location"]["pos"]["offset"].as_u64().unwrap() as usize;
        assert!(text[..offset].ends_with("struct "), "{found}");

        let searched = search(&mut session, json!({"name": "Point"}));
        assert_eq!(found_names(&searched), ["Point"]);
        let blocks = search(&mut session, json!({"name": "impl", "match": "prefix"}));
        assert_eq!(
            found_names(&blocks),
            [
                "impl Display for Point",
                "impl Point",
                "impl<T: Clone> From<T> for Wrapper<T>"
            ]
        );
    }

    fn found_names(result: &Value) -> Vec<&str> {
        result["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect()
    }
}

/// The size above which `search.tree` leaves a file out by default.
#[test]
fn a_file_over_8_mib_is_left_out_of_the_index() {
    let scratch = Scratch::new("large");
    let root = project(&scratch);
    let mut text = "fn in_a_large_file() {}\n".to_owned();
    text.push_str(&format!("// {}\n", "x".repeat(96)).repeat(8 * 1024 * 1024 / 100 + 1));
    assert!(text.len() > 8 * 1024 * 1024);
    fs::write(root.join("large.rs"), text).unwrap();
    let mut session = scratch.session();
    assert_eq!(index_root(&mut session, &root)["symbols"], PROJECT_SYMBOLS);
}
