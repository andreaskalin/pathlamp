//! Answers that arrive later: a provider that answers `Later` runs in
//! a job in a session with a main loop, and its answer comes as the
//! job's result and as `sym.upgraded`; under `codeless run` it runs in
//! the calling thread. The provider here is a test double that a test
//! holds; no external program is started.

mod sym_support;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use codeless_core::Session;
use codeless_index::{Answer, Hint, Provider, Query, Tier};
use codeless_model::{SymbolKind, SymbolRole};
use serde_json::{Value, json};

use sym_support::{Instrumented, Scratch, call, finish_index, index_root, project};

/// A tier 2 double that answers `Later` and, when run, gives `outcome`
/// once the test releases it.
struct Double {
    name: &'static str,
    outcome: Result<Vec<Hint>, String>,
    runs: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Double {
    fn new(outcome: Result<Vec<Hint>, String>, open: bool) -> Arc<Double> {
        Double::called("double", outcome, open)
    }

    fn called(name: &'static str, outcome: Result<Vec<Hint>, String>, open: bool) -> Arc<Double> {
        Arc::new(Double {
            name,
            outcome,
            runs: AtomicUsize::new(0),
            open: Mutex::new(open),
            opened: Condvar::new(),
        })
    }

    /// A double holding every run until [`release`](Self::release),
    /// whose run finds the definition of `dispatch` in `notes.txt`.
    fn held() -> Arc<Double> {
        Double::new(Ok(notes("dispatch")), false)
    }

    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }

    fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }
}

impl Provider for Double {
    fn name(&self) -> &'static str {
        self.name
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, _query: &Query) -> Answer {
        Answer::Later
    }

    fn later(&self, _query: &Query) -> Result<Vec<Hint>, String> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
        self.outcome.clone()
    }
}

/// The definition of `name` on the first line of `notes.txt`.
fn notes(name: &str) -> Vec<Hint> {
    vec![Hint {
        path: "notes.txt".to_owned(),
        line: 1,
        col: None,
        name: name.to_owned(),
        kind: SymbolKind::Function,
        role: SymbolRole::Definition,
        indexed_at: None,
    }]
}

/// The word tier 1 gives in `source` for the fixture's Rust and Python.
fn tier_one() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "tree-sitter"
    } else {
        "scopes"
    }
}

/// The fixture project in a session with `double`; served (with a
/// main loop) when `served`, and indexed when `indexed`.
fn session(scratch: &Scratch, double: &Arc<Double>, served: bool, indexed: bool) -> Session {
    let root = project(scratch);
    let mut session = scratch.session();
    session.add_symbol_provider(double.clone());
    if served {
        session.set_job_waker(|| {});
    }
    if indexed {
        index_root(&mut session, &root);
    }
    session
}

/// Each candidate's file, relative to `root`.
fn paths(root: &Path, result: &Value) -> Vec<String> {
    result["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|symbol| {
            let path = Path::new(symbol["location"]["path"].as_str().unwrap());
            path.strip_prefix(root)
                .unwrap_or_else(|_| panic!("{} is outside the root", path.display()))
                .display()
                .to_string()
        })
        .collect()
}

fn job_of(result: &Value) -> String {
    result["job"]
        .as_str()
        .unwrap_or_else(|| panic!("no job in {result}"))
        .to_owned()
}

#[test]
fn a_later_answer_comes_as_the_job_s_result_and_as_sym_upgraded_once() {
    let scratch = Scratch::new("later-served");
    let double = Double::held();
    let mut session = session(&scratch, &double, true, true);
    let root = scratch.root();
    let upgraded = session.registry().bus().subscribe("sym.upgraded");

    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(paths(&root, &first), ["src/main.rs", "tools/run.py"]);
    assert_eq!(first["source"], tier_one(), "{first}");
    assert_eq!(first["complete"], false, "{first}");
    assert_eq!(first["state"], "running", "{first}");
    let job = job_of(&first);

    double.release();
    let finished = session.wait_job(&job, None).unwrap();
    assert_eq!(paths(&root, &finished), ["notes.txt"]);
    assert_eq!(finished["source"], "double", "{finished}");
    assert_eq!(finished["complete"], true, "{finished}");
    assert!(finished.get("job").is_none(), "{finished}");

    let events: Vec<_> = upgraded.try_iter().collect();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].data["command"], "sym.definition");
    assert_eq!(events[0].data["query"], json!({"name": "dispatch"}));
    assert_eq!(events[0].data["result"], finished);

    let again = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(paths(&root, &again), ["notes.txt"]);
    assert_eq!(again["source"], "double", "{again}");
    assert!(again.get("job").is_none(), "{again}");
    assert_eq!(double.runs(), 1, "the kept answer starts nothing");
}

#[test]
fn a_double_that_finds_nothing_is_an_answer_too_published_and_kept() {
    let scratch = Scratch::new("later-nothing");
    let double = Double::new(Ok(Vec::new()), true);
    let mut session = session(&scratch, &double, true, true);
    let root = scratch.root();
    let upgraded = session.registry().bus().subscribe("sym.upgraded");

    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let finished = session.wait_job(&job_of(&first), None).unwrap();
    assert_eq!(paths(&root, &finished), ["src/main.rs", "tools/run.py"]);
    assert_eq!(finished["source"], tier_one(), "{finished}");
    assert!(finished.get("failed").is_none(), "{finished}");
    let events: Vec<_> = upgraded.try_iter().collect();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].data["result"], finished);

    let again = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert!(again.get("job").is_none(), "kept: {again}");
    assert_eq!(double.runs(), 1, "the kept answer starts nothing");
}

#[test]
fn one_double_failing_beside_one_that_answers_still_upgrades_and_names_the_failure() {
    let scratch = Scratch::new("later-partial");
    let good = Double::called("good", Ok(notes("dispatch")), true);
    let bad = Double::called("bad", Err("exited with 2".to_owned()), true);
    let root = project(&scratch);
    let mut session = scratch.session();
    session.add_symbol_provider(good.clone());
    session.add_symbol_provider(bad.clone());
    session.set_job_waker(|| {});
    index_root(&mut session, &root);
    let upgraded = session.registry().bus().subscribe("sym.upgraded");

    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let finished = session.wait_job(&job_of(&first), None).unwrap();
    assert_eq!(paths(&root, &finished), ["notes.txt"]);
    assert_eq!(finished["source"], "good", "{finished}");
    assert_eq!(finished["failed"], "bad: exited with 2", "{finished}");
    let events: Vec<_> = upgraded.try_iter().collect();
    assert_eq!(events.len(), 1, "{events:?}");

    let again = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    // What `good` said is kept; only `bad` is asked again.
    assert_eq!(paths(&root, &again), ["notes.txt"]);
    assert_eq!(again["waiting_for"], json!(["bad"]), "{again}");
    session.wait_job(&job_of(&again), None).unwrap();
    assert_eq!((good.runs(), bad.runs()), (1, 2));
}

#[test]
fn the_kept_answer_is_taken_once_and_another_query_drops_it() {
    let scratch = Scratch::new("later-kept");
    let double = Double::new(Ok(notes("dispatch")), true);
    let mut session = session(&scratch, &double, true, true);

    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    session.wait_job(&job_of(&first), None).unwrap();
    call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let third = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(third["state"], "running", "taken once: {third}");
    session.wait_job(&job_of(&third), None).unwrap();
    assert_eq!(double.runs(), 2);

    call(&mut session, "sym.references", json!({"name": "display"}));
    let after_other = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(after_other["state"], "running", "dropped: {after_other}");
    session.wait_job(&job_of(&after_other), None).unwrap();
}

#[test]
fn a_second_query_while_the_job_runs_cancels_it() {
    let scratch = Scratch::new("later-second");
    let double = Double::held();
    let mut session = session(&scratch, &double, true, true);
    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let second = call(&mut session, "sym.definition", json!({"name": "display"}));
    let status = call(&mut session, "job.status", json!({"job": job_of(&first)}));
    assert_eq!(status["state"], "cancelled", "{status}");
    double.release();
    session.wait_job(&job_of(&second), None).unwrap();
}

#[test]
fn without_a_loop_the_double_answers_in_the_calling_thread() {
    let scratch = Scratch::new("later-run");
    let double = Double::new(Ok(notes("dispatch")), true);
    let mut session = session(&scratch, &double, false, true);
    let root = scratch.root();
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(paths(&root, &result), ["notes.txt"]);
    assert_eq!(result["source"], "double", "{result}");
    assert_eq!(result["complete"], true, "{result}");
    assert!(result.get("job").is_none(), "{result}");
    assert!(result.get("state").is_none(), "{result}");
    assert_eq!(double.runs(), 1);
}

#[test]
fn a_failing_double_leaves_tier_one_and_says_why_in_the_job_s_result() {
    for reason in ["exited with 2", "timed out after 5 s"] {
        let scratch = Scratch::new("later-fails");
        let double = Double::new(Err(reason.to_owned()), true);
        let mut session = session(&scratch, &double, true, true);
        let root = scratch.root();
        let upgraded = session.registry().bus().subscribe("sym.upgraded");

        let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        let job = job_of(&first);
        let finished = session.wait_job(&job, None).unwrap();
        assert_eq!(paths(&root, &finished), ["src/main.rs", "tools/run.py"]);
        assert_eq!(finished["source"], tier_one(), "{finished}");
        assert_eq!(finished["failed"], format!("double: {reason}"));
        assert_eq!(upgraded.try_iter().count(), 0, "no sym.upgraded");

        let status = call(&mut session, "job.status", json!({"job": job}));
        assert_eq!(status["state"], "done", "{status}");
        assert_eq!(status["result"], finished);
    }
}

#[test]
fn with_no_index_the_first_call_starts_both_jobs_and_names_the_double_s() {
    let scratch = Scratch::new("later-both");
    let double = Double::held();
    let source = Instrumented::held();
    let mut session = session(&scratch, &double, true, false);
    session.set_symbol_source(source.clone());
    let root = scratch.root();
    // Tier 1 is the open document's own symbols.
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/main.rs")}),
    );
    let highlighting = session.highlight(None, None).unwrap();
    session.wait_job(&highlighting.job, None).unwrap();

    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(paths(&root, &first), ["src/main.rs"]);
    assert_eq!(first["complete"], false, "{first}");
    let job = job_of(&first);
    let jobs = call(&mut session, "job.list", json!({}))["jobs"].clone();
    let commands: Vec<&str> = jobs
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["state"] == "running")
        .map(|j| j["command"].as_str().unwrap())
        .collect();
    assert_eq!(commands.len(), 2, "{jobs}");
    assert!(commands.contains(&"sym.index"), "{jobs}");
    let named = jobs
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["job"] == job.as_str())
        .unwrap();
    assert_eq!(named["command"], "sym.definition", "{jobs}");

    double.release();
    let finished = session.wait_job(&job, None).unwrap();
    assert_eq!(paths(&root, &finished), ["notes.txt"]);
    assert_eq!(finished["complete"], false, "the index still runs");
    finish_index(&mut session, &source);
}

#[test]
fn a_name_tier_one_lacks_is_not_found_with_the_job_in_its_data() {
    let scratch = Scratch::new("later-not-found");
    let double = Double::new(Ok(notes("dispatch")), false);
    let mut session = session(&scratch, &double, true, true);
    let error = session
        .dispatch("sym.definition", json!({"name": "dispatch_more"}))
        .unwrap_err();
    assert_eq!((error.code(), error.kind()), (1001, "sym.not_found"));
    assert_eq!(error.data("complete"), Some(&json!(false)));
    let job = error
        .data("job")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("no job in {error:?}"))
        .to_owned();
    double.release();
    session.wait_job(&job, None).unwrap();
}

#[test]
fn the_same_query_while_its_job_runs_names_that_job_and_starts_nothing() {
    let scratch = Scratch::new("later-same");
    let double = Double::held();
    let mut session = session(&scratch, &double, true, true);
    let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let second = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(job_of(&second), job_of(&first));
    assert_eq!(second["state"], "running", "{second}");
    double.release();
    session.wait_job(&job_of(&first), None).unwrap();
    assert_eq!(double.runs(), 1);
}

/// The fixture project, not indexed, with the highlighting of
/// `src/main.rs` done: tier 1 is that document's own symbols, and the
/// index job is held by the returned source.
fn unindexed(scratch: &Scratch, double: Option<&Arc<Double>>) -> (Session, Arc<Instrumented>) {
    let _ = project(scratch);
    let mut session = scratch.session();
    if let Some(double) = double {
        session.add_symbol_provider(double.clone());
    }
    session.set_job_waker(|| {});
    let source = Instrumented::held();
    session.set_symbol_source(source.clone());
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/main.rs")}),
    );
    let highlighting = session.highlight(None, None).unwrap();
    session.wait_job(&highlighting.job, None).unwrap();
    (session, source)
}

#[test]
fn the_result_says_what_the_answer_waits_for() {
    // Only the index.
    let scratch = Scratch::new("later-waits-index");
    let (mut held, source) = unindexed(&scratch, None);
    let result = call(&mut held, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["complete"], false, "{result}");
    assert_eq!(result["waiting_for"], json!(["index"]), "{result}");
    source.release();

    // Only the provider's later job.
    let scratch = Scratch::new("later-waits-double");
    let double = Double::held();
    let mut session = session(&scratch, &double, true, true);
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["waiting_for"], json!(["double"]), "{result}");
    double.release();
    let finished = session.wait_job(&job_of(&result), None).unwrap();
    assert_eq!(finished["complete"], true, "{finished}");
    assert!(finished.get("waiting_for").is_none(), "{finished}");

    // Both, the index first.
    let scratch = Scratch::new("later-waits-both");
    let double = Double::held();
    let (mut session, source) = unindexed(&scratch, Some(&double));
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(
        result["waiting_for"],
        json!(["index", "double"]),
        "{result}"
    );
    double.release();
    session.wait_job(&job_of(&result), None).unwrap();
    finish_index(&mut session, &source);
}

/// The lines of the current document, the session's results.
fn shown_lines(session: &mut Session) -> Vec<String> {
    let text = call(session, "doc.text", json!({}));
    text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// The lines `result` has: each candidate as `path:line`, relative to
/// `root`, which is what its results document shows first on a line.
fn listed(root: &Path, result: &Value) -> Vec<String> {
    result["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|symbol| {
            let path = Path::new(symbol["location"]["path"].as_str().unwrap());
            let line = symbol["location"]["pos"]["line"].as_u64().unwrap();
            format!("{}:{line}:", path.strip_prefix(root).unwrap().display())
        })
        .collect()
}

mod list_shown {
    use super::*;

    /// Opens `src/main.rs`, asks for `dispatch` (two candidates in the
    /// files: a results document), lets the double answer and waits.
    #[test]
    fn a_later_answer_is_the_list_the_session_shows() {
        let scratch = Scratch::new("later-list");
        let double = Double::held();
        let mut session = session(&scratch, &double, true, true);
        let root = scratch.root();
        call(
            &mut session,
            "doc.open",
            json!({"path": scratch.path("src/main.rs")}),
        );
        let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(first["followed"], false, "{first}");
        assert_eq!(shown_lines(&mut session).len(), 2);
        double.release();
        let finished = session.wait_job(&job_of(&first), None).unwrap();
        assert_eq!(paths(&root, &finished), ["notes.txt"], "{finished}");
        let shown = shown_lines(&mut session);
        let expected = listed(&root, &finished);
        assert_eq!(shown.len(), expected.len(), "{shown:?}");
        for (line, start) in shown.iter().zip(&expected) {
            assert!(line.starts_with(start.as_str()), "{shown:?} / {expected:?}");
        }
    }

    /// While the index is built, the later answer is not complete, and
    /// says what it waits for.
    #[test]
    fn an_answer_before_the_index_is_not_complete_and_its_list_is_shown() {
        let scratch = Scratch::new("later-list-index");
        let double = Double::held();
        let (mut session, source) = unindexed(&scratch, Some(&double));
        let root = scratch.root();
        // Tier 1 is the open documents' own symbols: two define it.
        call(
            &mut session,
            "doc.open",
            json!({"path": scratch.path("tools/run.py")}),
        );
        let highlighting = session.highlight(None, None).unwrap();
        session.wait_job(&highlighting.job, None).unwrap();
        let first = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(first["followed"], false, "{first}");
        double.release();
        let finished = session.wait_job(&job_of(&first), None).unwrap();
        assert_eq!(finished["complete"], false, "{finished}");
        assert_eq!(finished["waiting_for"], json!(["index"]), "{finished}");
        let shown = shown_lines(&mut session);
        let expected = listed(&root, &finished);
        assert_eq!(shown.len(), expected.len(), "{shown:?}");
        for (line, start) in shown.iter().zip(&expected) {
            assert!(line.starts_with(start.as_str()), "{shown:?} / {expected:?}");
        }
        assert!(shown.iter().all(|line| !line.contains("indexing")));
        finish_index(&mut session, &source);
    }

    /// A first answer of one candidate was a jump: the later answer
    /// puts no list in its place, and goes nowhere.
    #[test]
    fn a_question_that_jumped_gets_no_list_from_the_later_answer() {
        let scratch = Scratch::new("later-list-jumped");
        let double = Double::held();
        let mut session = session(&scratch, &double, true, true);
        call(
            &mut session,
            "doc.open",
            json!({"path": scratch.path("tools/run.py")}),
        );
        let first = call(&mut session, "sym.definition", json!({"name": "display"}));
        assert_eq!(first["followed"], true, "{first}");
        let before = call(&mut session, "doc.text", json!({}));
        double.release();
        session.wait_job(&job_of(&first), None).unwrap();
        assert_eq!(call(&mut session, "doc.text", json!({})), before);
        let back = call(&mut session, "nav.back", json!({}));
        assert!(!back.to_string().contains("results:"), "{back}");
    }
}
