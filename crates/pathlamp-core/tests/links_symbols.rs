//! Symbols in prose (`doc.links`, `nav.follow`): an identifier written
//! in inline code is a link of kind `implicit-symbol` once the project
//! defines it, in the index or in an open document. A session with a
//! loop finds the links in the job `doc.implicit_links`, and finds them
//! again when the index of the project is there or another.

mod sym_support;

use serde_json::{Value, json};

use pathlamp_core::Session;
use sym_support::{Scratch, call, index, index_root, project, write};

const COMMAND: &str = "doc.implicit_links";

const NOTES: &str = "See [the plan](plan.md), `src/main.rs`, `dispatch`, `display`, \
                     `nonesuch`, `a b`, `fn()`, `42`.\n";

fn notes(scratch: &Scratch, text: &str) -> String {
    write(&scratch.root(), "notes.md", text);
    scratch.path("notes.md")
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn of_kind<'a>(result: &'a Value, kind: &str) -> Vec<&'a Value> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == kind)
        .collect()
}

fn symbol_targets(result: &Value) -> Vec<&str> {
    of_kind(result, "implicit-symbol")
        .iter()
        .map(|l| l["target"].as_str().unwrap())
        .collect()
}

fn detection_jobs(session: &mut Session) -> Vec<Value> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == COMMAND)
        .cloned()
        .collect()
}

/// Waits for every detection job that runs, and collects it.
fn wait_detection(session: &mut Session) {
    for job in detection_jobs(session) {
        if job["state"] == "running" {
            session
                .wait_job(job["job"].as_str().unwrap(), None)
                .unwrap();
        }
    }
}

fn served(scratch: &Scratch) -> Session {
    let mut session = scratch.session();
    session.set_job_waker(|| {});
    session
}

fn lines(session: &mut Session) -> Vec<String> {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

// Without a loop.

#[test]
fn an_identifier_the_indexed_project_defines_is_a_symbol_link_on_its_code_span() {
    let scratch = Scratch::new("sym-links");
    let root = project(&scratch);
    let path = notes(&scratch, NOTES);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let result = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    assert_eq!(symbol_targets(&result), ["sym:dispatch", "sym:display"]);
    let all: Vec<(&str, &str, &str)> = result["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["id"].as_str().unwrap(),
                l["kind"].as_str().unwrap(),
                l["target"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        all,
        [
            ("l1", "explicit", "plan.md"),
            ("l2", "implicit-path", "src/main.rs"),
            ("l3", "implicit-symbol", "sym:dispatch"),
            ("l4", "implicit-symbol", "sym:display"),
        ]
    );
    for link in of_kind(&result, "implicit-symbol") {
        let at = |end: &str| link["source"][end]["offset"].as_u64().unwrap() as usize;
        let name = link["target"]
            .as_str()
            .unwrap()
            .strip_prefix("sym:")
            .unwrap();
        assert_eq!(&NOTES[at("start")..at("end")], format!("`{name}`"));
    }
}

#[test]
fn the_target_is_the_text_as_written_and_a_file_name_is_a_path_link_first() {
    let scratch = Scratch::new("sym-written");
    let root = project(&scratch);
    let path = notes(
        &scratch,
        "Use `Point::dispatch`, `run.dispatch` and `run.py`.\n",
    );
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let result = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(
        symbol_targets(&result),
        ["sym:Point::dispatch", "sym:run.dispatch"]
    );
    let paths: Vec<&str> = of_kind(&result, "implicit-path")
        .iter()
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["tools/run.py"]);
}

#[test]
fn without_an_index_there_are_no_symbol_links_and_the_answer_is_complete() {
    let scratch = Scratch::new("sym-none");
    project(&scratch);
    let path = notes(&scratch, NOTES);
    let mut session = scratch.session();
    let result = call(&mut session, "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    assert_eq!(symbol_targets(&result), [] as [&str; 0]);
    assert_eq!(of_kind(&result, "implicit-path").len(), 1);
    let info = call(&mut session, "session.info", json!({}));
    let jobs = call(&mut session, "job.list", json!({}));
    assert_eq!(jobs["jobs"], json!([]), "no sym.index was started: {info}");
}

#[test]
fn following_a_symbol_link_goes_to_the_one_definition_or_lists_the_several() {
    let scratch = Scratch::new("sym-follow");
    let root = project(&scratch);
    let path = notes(&scratch, "`display` `dispatch` `Point::dispatch`\n");
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &path);
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(
        symbol_targets(&links),
        ["sym:display", "sym:dispatch", "sym:Point::dispatch"]
    );

    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["kind"], "location");
    assert_eq!(followed["location"]["path"], scratch.path("src/main.rs"));
    assert_eq!(followed["location"]["pos"]["line"], 5);
    assert_eq!(call(&mut session, "doc.info", json!({}))["kind"], "source");
    assert_eq!(call(&mut session, "nav.back", json!({}))["path"], path);

    for (id, name) in [("l2", "dispatch"), ("l3", "dispatch")] {
        let followed = call(&mut session, "nav.follow", json!({ "link": id }));
        assert_eq!(followed["kind"], "location");
        let list = format!("results:sym.definition:{name}");
        assert_eq!(followed["location"]["path"], list);
        let info = call(&mut session, "doc.info", json!({}));
        assert_eq!(
            (info["path"].as_str(), info["kind"].as_str()),
            (Some(list.as_str()), Some("results"))
        );
        let shown = lines(&mut session);
        assert_eq!(shown.len(), 2, "{shown:?}");
        assert!(shown[0].contains("src/main.rs:1: "), "{}", shown[0]);
        assert!(shown[1].contains("tools/run.py:1: "), "{}", shown[1]);
        if id == "l2" {
            let second = call(&mut session, "nav.follow", json!({"link": "l2"}));
            assert_eq!(second["location"]["path"], scratch.path("tools/run.py"));
            assert_eq!(call(&mut session, "nav.back", json!({}))["path"], list);
        }
        assert_eq!(call(&mut session, "nav.back", json!({}))["path"], path);
    }
}

#[test]
fn a_symbol_link_is_not_broken_and_the_option_off_removes_and_refuses_them() {
    let scratch = Scratch::new("sym-option");
    let root = project(&scratch);
    let path = notes(&scratch, "`display`\n");
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &path);
    let checked = call(&mut session, "doc.links", json!({"check": true}));
    let links = of_kind(&checked, "implicit-symbol");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["broken"], false);

    call(
        &mut session,
        "config.set",
        json!({"name": "nav.implicit_links", "value": false}),
    );
    let off = call(&mut session, "doc.links", json!({}));
    assert_eq!(symbol_targets(&off), [] as [&str; 0]);
    let error = session
        .dispatch("nav.follow", json!({"link": "l1"}))
        .unwrap_err();
    assert_eq!(error.kind(), "nav.no_link");
}

#[test]
fn a_definition_gone_since_the_link_was_made_is_a_not_found_error() {
    let scratch = Scratch::new("sym-gone");
    let root = project(&scratch);
    let path = notes(&scratch, "`display`\n");
    let mut session = scratch.session();
    index_root(&mut session, &root);
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    write(&root, "src/main.rs", "fn main() {}\n");
    index(
        &mut session,
        json!({"path": root.to_str().unwrap(), "rebuild": true}),
    );
    let error = session
        .dispatch("nav.follow", json!({"link": "l1"}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
}

// With a loop.

#[test]
fn the_links_are_found_again_when_the_index_is_there_and_once_per_index() {
    let scratch = Scratch::new("sym-loop");
    let root = project(&scratch);
    let path = notes(&scratch, NOTES);
    let mut session = served(&scratch);
    open(&mut session, &path);

    let first = call(&mut session, "doc.links", json!({}));
    assert_eq!(first["complete"], false);
    wait_detection(&mut session);
    let before = call(&mut session, "doc.links", json!({}));
    assert_eq!(before["complete"], true);
    assert_eq!(symbol_targets(&before), [] as [&str; 0]);
    assert_eq!(of_kind(&before, "implicit-path").len(), 1);
    assert_eq!(detection_jobs(&mut session).len(), 1);

    index_root(&mut session, &root);
    let asked = call(&mut session, "doc.links", json!({}));
    assert_eq!(asked["complete"], false);
    assert_eq!(symbol_targets(&asked), [] as [&str; 0], "the links so far");
    assert_eq!(of_kind(&asked, "implicit-path").len(), 1);
    let jobs = detection_jobs(&mut session);
    assert_eq!(jobs.len(), 2, "{jobs:?}");
    assert!(jobs.iter().all(|j| j["command"] == COMMAND));
    call(&mut session, "doc.links", json!({}));
    assert_eq!(detection_jobs(&mut session).len(), 2, "not twice");

    wait_detection(&mut session);
    let after = call(&mut session, "doc.links", json!({}));
    assert_eq!(after["complete"], true);
    assert_eq!(symbol_targets(&after), ["sym:dispatch", "sym:display"]);
    assert_eq!(of_kind(&after, "implicit-path").len(), 1);
    call(&mut session, "doc.links", json!({}));
    assert_eq!(
        detection_jobs(&mut session).len(),
        2,
        "a further ask starts none"
    );

    index(
        &mut session,
        json!({"path": root.to_str().unwrap(), "rebuild": true}),
    );
    let rebuilt = call(&mut session, "doc.links", json!({}));
    assert_eq!(rebuilt["complete"], false);
    assert_eq!(detection_jobs(&mut session).len(), 3);
    call(&mut session, "doc.links", json!({}));
    assert_eq!(detection_jobs(&mut session).len(), 3, "once");
    wait_detection(&mut session);
    let last = call(&mut session, "doc.links", json!({}));
    assert_eq!(last["complete"], true);
    assert_eq!(symbol_targets(&last), ["sym:dispatch", "sym:display"]);
    assert_eq!(detection_jobs(&mut session).len(), 3);
}

#[test]
fn the_names_of_an_open_extracted_source_document_count_without_an_index() {
    let scratch = Scratch::new("sym-open");
    project(&scratch);
    let path = notes(&scratch, "`dispatch` `display`\n");
    let mut session = served(&scratch);
    open(&mut session, &scratch.path("src/main.rs"));
    let highlighting = session.highlight(None, None).unwrap();
    session.wait_job(&highlighting.job, None).unwrap();
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    wait_detection(&mut session);
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(links["complete"], true);
    assert_eq!(symbol_targets(&links), ["sym:dispatch", "sym:display"]);

    let followed = call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(followed["kind"], "location");
    assert_eq!(followed["location"]["path"], scratch.path("src/main.rs"));
    let jobs = call(&mut session, "job.list", json!({}));
    let index = jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["command"] == "sym.index")
        .unwrap_or_else(|| panic!("{jobs}"));
    // The job writes its cache into the scratch directory: let it end
    // before the directory is removed.
    session
        .wait_job(index["job"].as_str().unwrap(), None)
        .unwrap();
}

#[test]
fn only_the_definitions_of_an_open_source_document_count_not_its_references() {
    let scratch = Scratch::new("sym-open-refs");
    project(&scratch);
    write(
        &scratch.root(),
        "src/calls.rs",
        "fn entry() {\n    elsewhere();\n}\n",
    );
    let path = notes(&scratch, "`entry` `elsewhere`\n");
    let mut session = served(&scratch);
    open(&mut session, &scratch.path("src/calls.rs"));
    let highlighting = session.highlight(None, None).unwrap();
    session.wait_job(&highlighting.job, None).unwrap();
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));
    wait_detection(&mut session);
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(links["complete"], true);
    assert_eq!(symbol_targets(&links), ["sym:entry"]);
}

#[test]
fn the_cache_is_read_in_the_calling_thread_only_where_there_is_no_loop() {
    let scratch = Scratch::new("sym-cache-read");
    let root = project(&scratch);
    let path = notes(&scratch, NOTES);
    let mut indexing = scratch.session();
    index_root(&mut indexing, &root);
    drop(indexing);
    assert!(!scratch.cache_files_in(&scratch.cache()).is_empty());

    let mut without_loop = scratch.session();
    let result = call(&mut without_loop, "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    assert_eq!(
        symbol_targets(&result),
        ["sym:dispatch", "sym:display"],
        "the cache is read at once"
    );

    let mut with_loop = served(&scratch);
    open(&mut with_loop, &path);
    call(&mut with_loop, "doc.links", json!({}));
    wait_detection(&mut with_loop);
    let result = call(&mut with_loop, "doc.links", json!({}));
    assert_eq!(result["complete"], true);
    assert_eq!(
        symbol_targets(&result),
        [] as [&str; 0],
        "a loop is not held up by reading the cache"
    );
}

#[test]
fn a_cancelled_detection_is_not_started_again_for_the_same_index_but_for_another() {
    let scratch = Scratch::new("sym-cancelled");
    let root = project(&scratch);
    let path = notes(&scratch, NOTES);
    let mut session = served(&scratch);
    let (open_gate, gate) = std::sync::mpsc::channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    session.hold_implicit_links(move || {
        let _ = gate.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    open(&mut session, &path);
    let cancel_and_ask = |session: &mut Session| {
        let jobs = detection_jobs(session);
        let last = jobs.last().expect("a job");
        call(session, "job.cancel", json!({"job": last["job"]}));
        call(session, "doc.links", json!({}));
        detection_jobs(session).len()
    };

    call(&mut session, "doc.links", json!({}));
    assert_eq!(detection_jobs(&mut session).len(), 1);
    assert_eq!(cancel_and_ask(&mut session), 1, "no index twice");

    index_root(&mut session, &root);
    call(&mut session, "doc.links", json!({}));
    assert_eq!(detection_jobs(&mut session).len(), 2, "another index");
    assert_eq!(cancel_and_ask(&mut session), 2, "the same index twice");

    index(
        &mut session,
        json!({"path": root.to_str().unwrap(), "rebuild": true}),
    );
    call(&mut session, "doc.links", json!({}));
    assert_eq!(detection_jobs(&mut session).len(), 3, "another index again");
    drop(open_gate);
}

/// The index comes while the job that knew of none runs, and is asked
/// about once, as a client does.
#[test]
fn an_index_that_comes_while_the_links_are_looked_for_is_asked_once() {
    let scratch = Scratch::new("sym-meanwhile");
    let root = project(&scratch);
    let path = notes(&scratch, NOTES);
    let mut session = served(&scratch);
    let (open_gate, gate) = std::sync::mpsc::channel::<()>();
    let gate = std::sync::Mutex::new(gate);
    session.hold_implicit_links(move || {
        let _ = gate.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    open(&mut session, &path);
    call(&mut session, "doc.links", json!({}));

    index_root(&mut session, &root);
    call(&mut session, "doc.links", json!({}));
    call(&mut session, "doc.links", json!({}));
    assert_eq!(detection_jobs(&mut session).len(), 1, "one at a time");
    drop(open_gate);
    wait_detection(&mut session);
    wait_detection(&mut session);
    let after = call(&mut session, "doc.links", json!({}));
    assert_eq!(after["complete"], true);
    assert_eq!(symbol_targets(&after), ["sym:dispatch", "sym:display"]);
    assert_eq!(of_kind(&after, "implicit-path").len(), 1);
    assert_eq!(detection_jobs(&mut session).len(), 2);
}
