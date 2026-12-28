//! `Session::fill_list`: a list that a `sym.*` command made while its
//! answer was not complete is made again in place, with what is known
//! now. A provider that answers later has been asked by the command, and
//! is not asked a second time. It is a test double here, which the test
//! holds; no external program is started.

mod sym_support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use pathlamp_core::Session;
use pathlamp_index::{Answer, Hint, Provider, Query, Tier};
use pathlamp_model::{SymbolKind, SymbolRole};
use serde_json::{Value, json};

use sym_support::{Instrumented, Scratch, call, finish_index, project};

const DEFINITIONS: &str = "results:sym.definition:dispatch";
const REFERENCES: &str = "results:sym.references:handle";

/// A tier 2 double whose run finds `dispatch` in `notes.txt`, or fails,
/// once it is released.
struct Double {
    fails: bool,
    panics: bool,
    runs: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Double {
    fn new(fails: bool) -> Arc<Double> {
        Double::ending(fails, false)
    }

    /// A double whose run panics, which ends its job in state `error`.
    fn panicking() -> Arc<Double> {
        Double::ending(false, true)
    }

    fn ending(fails: bool, panics: bool) -> Arc<Double> {
        Arc::new(Double {
            fails,
            panics,
            runs: AtomicUsize::new(0),
            open: Mutex::new(false),
            opened: Condvar::new(),
        })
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
        "double"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, query: &Query) -> Answer {
        match query {
            Query::Definitions(_) | Query::Callers(_) | Query::Callees(_) => Answer::Later,
            _ => Answer::None,
        }
    }

    fn later(&self, _query: &Query) -> Result<Vec<Hint>, String> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
        drop(open);
        assert!(!self.panics, "the double panics");
        if self.fails {
            return Err("exited with 2".to_owned());
        }
        Ok(vec![Hint {
            path: "notes.txt".to_owned(),
            line: 1,
            col: None,
            name: "dispatch".to_owned(),
            kind: SymbolKind::Function,
            role: SymbolRole::Definition,
            indexed_at: None,
        }])
    }
}

/// The fixture project, not indexed, with `src/main.rs` and
/// `tools/run.py` open and their symbols there; the index job is held by
/// the returned source.
fn unindexed(scratch: &Scratch, double: Option<&Arc<Double>>) -> (Session, Arc<Instrumented>) {
    let _ = project(scratch);
    let mut session = scratch.session();
    if let Some(double) = double {
        session.add_symbol_provider(double.clone());
    }
    session.set_job_waker(|| {});
    let source = Instrumented::held();
    session.set_symbol_source(source.clone());
    for file in ["tools/run.py", "src/main.rs"] {
        call(
            &mut session,
            "doc.open",
            json!({"path": scratch.path(file)}),
        );
        let highlighting = session.highlight(None, None).unwrap();
        session.wait_job(&highlighting.job, None).unwrap();
    }
    (session, source)
}

/// The beginnings, `path:line`, of the lines of the current document.
fn shown(session: &mut Session) -> Vec<String> {
    let text = call(session, "doc.text", json!({}));
    let lines = text["text"].as_str().unwrap().split('\n');
    lines
        .map(|line| line.splitn(3, ':').take(2).collect::<Vec<_>>().join(":"))
        .collect()
}

fn entries(session: &mut Session) -> usize {
    let history = call(session, "nav.history", json!({}));
    history["entries"].as_array().unwrap().len()
}

fn ask(session: &mut Session, method: &str, name: &str) -> Value {
    let result = call(session, method, json!({"name": name}));
    assert_eq!(result["complete"], false, "{result}");
    result
}

fn job_of(result: &Value) -> String {
    result["job"].as_str().unwrap().to_owned()
}

#[test]
fn a_list_is_made_again_in_place_once_for_each_time_there_may_be_more() {
    let scratch = Scratch::new("fill-references");
    let (mut session, source) = unindexed(&scratch, None);
    ask(&mut session, "sym.references", "handle");
    assert_eq!(
        shown(&mut session),
        ["no references to handle yet (indexing)"]
    );
    let before = entries(&mut session);

    let while_indexing = session.fill_list(REFERENCES).unwrap().unwrap();
    assert!(!while_indexing.complete);

    finish_index(&mut session, &source);
    let filled = session.fill_list(REFERENCES).unwrap().unwrap();
    assert!(filled.complete);
    assert_eq!(filled.entries, 1);
    assert_ne!(filled.source, "none");
    assert_eq!(shown(&mut session), ["server.go:4"]);
    assert_eq!(entries(&mut session), before);

    assert!(session.fill_list(REFERENCES).is_none(), "it is complete");
    assert!(session.fill_list("results:x").is_none(), "no such list");
}

/// The provider's lines stay in the list, also when another question has
/// taken what was kept of its answer.
#[test]
fn what_a_provider_said_before_the_index_was_ready_stays_in_the_list() {
    let scratch = Scratch::new("fill-said");
    let double = Double::new(false);
    let (mut session, source) = unindexed(&scratch, Some(&double));
    let first = ask(&mut session, "sym.definition", "dispatch");
    assert_eq!(shown(&mut session), ["src/main.rs:1", "tools/run.py:1"]);
    double.release();
    session.wait_job(&job_of(&first), None).unwrap();
    assert_eq!(shown(&mut session), ["notes.txt:1"]);
    call(&mut session, "sym.search", json!({"name": "display"}));

    finish_index(&mut session, &source);
    let filled = session.fill_list(DEFINITIONS).unwrap().unwrap();

    assert_eq!((filled.complete, filled.entries), (true, 1));
    assert_eq!(filled.source, "double");
    assert_eq!(shown(&mut session), ["notes.txt:1"], "not followed");
    assert_eq!(double.runs(), 1);
}

#[test]
fn a_provider_that_failed_is_not_asked_again() {
    let scratch = Scratch::new("fill-failed");
    let double = Double::new(true);
    let (mut session, source) = unindexed(&scratch, Some(&double));
    let first = ask(&mut session, "sym.definition", "dispatch");
    double.release();
    session.wait_job(&job_of(&first), None).unwrap();

    finish_index(&mut session, &source);
    let filled = session.fill_list(DEFINITIONS).unwrap().unwrap();

    assert!(filled.complete);
    assert_eq!(shown(&mut session), ["src/main.rs:1", "tools/run.py:1"]);
    assert_eq!(double.runs(), 1);
}

#[test]
fn a_provider_still_asked_when_the_index_is_ready_fills_the_list_when_it_answers() {
    let scratch = Scratch::new("fill-running");
    let double = Double::new(false);
    let (mut session, source) = unindexed(&scratch, Some(&double));
    let first = ask(&mut session, "sym.definition", "dispatch");

    finish_index(&mut session, &source);
    let filled = session.fill_list(DEFINITIONS).unwrap().unwrap();
    assert!(!filled.complete, "the provider is still asked");
    assert_eq!(shown(&mut session), ["src/main.rs:1", "tools/run.py:1"]);

    double.release();
    session.wait_job(&job_of(&first), None).unwrap();
    assert_eq!(shown(&mut session), ["notes.txt:1"]);
    let filled = session.fill_list(DEFINITIONS).unwrap().unwrap();
    assert_eq!((filled.complete, filled.entries), (true, 1));
    assert_eq!(double.runs(), 1);
}

#[test]
fn a_provider_that_was_cancelled_has_not_answered() {
    let scratch = Scratch::new("fill-cancelled");
    let double = Double::new(false);
    let (mut session, source) = unindexed(&scratch, Some(&double));
    let first = ask(&mut session, "sym.definition", "dispatch");
    // Another question of the provider cancels the job of the first.
    let other = session.dispatch("sym.definition", json!({"name": "nosuch"}));
    assert!(other.is_err());
    double.release();
    assert!(session.wait_job(&job_of(&first), None).is_err());

    finish_index(&mut session, &source);
    let runs = double.runs();
    for _ in 0..2 {
        let filled = session.fill_list(DEFINITIONS).unwrap().unwrap();
        assert!(!filled.complete);
        assert_eq!(filled.awaits, [""; 0], "nothing more will come");
    }
    assert_eq!(shown(&mut session), ["src/main.rs:1", "tools/run.py:1"]);
    assert_eq!(double.runs(), runs, "not asked again");
}

/// The text of the current document.
fn words(session: &mut Session) -> String {
    let text = call(session, "doc.text", json!({}));
    text["text"].as_str().unwrap().to_owned()
}

/// The commands whose empty list says what it still waits for, each with a
/// name the fixture has no call for, and the word of its list.
const EMPTY_CALLS: [(&str, &str, &str); 2] = [
    ("sym.callers", "main", "callers"),
    ("sym.callees", "discard", "callees"),
];

#[test]
fn an_empty_list_whose_provider_is_still_asked_says_so() {
    for (method, name, word) in EMPTY_CALLS {
        let scratch = Scratch::new("fill-asked");
        let double = Double::new(false);
        let (mut session, source) = unindexed(&scratch, Some(&double));
        let first = ask(&mut session, method, name);

        finish_index(&mut session, &source);
        let list = format!("results:{method}:{name}");
        let filled = session.fill_list(&list).unwrap().unwrap();
        let said = words(&mut session);
        double.release();
        session.wait_job(&job_of(&first), None).unwrap();

        assert!(!filled.complete, "{method}");
        assert_eq!(
            said.trim_end(),
            format!("no {word} of {name} yet: an external index is still asked")
        );
    }
}

/// A list made while the project is not indexed and its provider asked,
/// filled in once the job was cancelled and the index is there.
#[test]
fn an_empty_list_whose_provider_s_job_was_cancelled_says_it_was_not_answered() {
    for (method, name, word) in EMPTY_CALLS {
        let scratch = Scratch::new("fill-not-answered");
        let double = Double::new(false);
        let (mut session, source) = unindexed(&scratch, Some(&double));
        let first = ask(&mut session, method, name);
        call(&mut session, "job.cancel", json!({"job": job_of(&first)}));
        double.release();

        finish_index(&mut session, &source);
        let list = format!("results:{method}:{name}");
        let filled = session.fill_list(&list).unwrap().unwrap();

        assert!(!filled.complete, "{method}");
        let said = words(&mut session);
        assert!(
            said.starts_with(&format!("no {word} of {name}")),
            "{method}: {said}"
        );
        assert!(!said.contains("still asked"), "{method}: {said}");
        assert!(said.contains("not answered"), "{method}: {said}");
    }
}

/// The same for a provider that failed, which ends its job `done` with
/// `failed`, and for one whose job ends in state `error`.
#[test]
fn an_empty_list_whose_provider_failed_says_it_was_not_answered() {
    for (method, name, word) in EMPTY_CALLS {
        for (double, ends_in_error) in [(Double::new(true), false), (Double::panicking(), true)] {
            let scratch = Scratch::new("fill-failed-empty");
            let (mut session, source) = unindexed(&scratch, Some(&double));
            let first = ask(&mut session, method, name);
            double.release();
            let ended = session.wait_job(&job_of(&first), None);
            assert_eq!(ended.is_err(), ends_in_error, "{method}: {ended:?}");

            finish_index(&mut session, &source);
            let list = format!("results:{method}:{name}");
            session.fill_list(&list).unwrap().unwrap();

            let said = words(&mut session);
            assert!(
                said.starts_with(&format!("no {word} of {name}")),
                "{method}: {said}"
            );
            assert!(!said.contains("still asked"), "{method}: {said}");
            assert!(said.contains("not answered"), "{method}: {said}");
            assert_eq!(double.runs(), 1, "{method}");
        }
    }
}

/// The other project of the scratch directory, with nothing of the first.
fn index_the_other(session: &mut Session, scratch: &Scratch) {
    let root = scratch.other_root();
    sym_support::write(&root, "x.rs", "fn bee() {}\n");
    sym_support::index_root(session, &root);
}

/// The list has the entries of its project's index, which another
/// project's has replaced: it is left as it is, and its project is indexed
/// again, once.
#[test]
fn a_list_is_not_made_again_from_the_index_of_another_project() {
    for (method, name, list, entries) in [
        ("sym.definition", "dispatch", DEFINITIONS, 2),
        ("sym.references", "handle", REFERENCES, 1),
    ] {
        let scratch = Scratch::new("fill-other");
        let double = Double::new(false);
        let (mut session, source) = unindexed(&scratch, Some(&double));
        call(
            &mut session,
            "doc.close",
            json!({"path": scratch.path("tools/run.py")}),
        );
        source.release();
        sym_support::index_root(&mut session, &scratch.root());
        let main = scratch.path("src/main.rs");
        call(&mut session, "doc.open", json!({"path": main}));
        let indexing = call(&mut session, "sym.index", json!({"path": scratch.root()}));
        ask(&mut session, method, name);
        let before = shown(&mut session);
        session.wait_job(&job_of(&indexing), None).unwrap();
        index_the_other(&mut session, &scratch);

        let kept = session.fill_list(list).unwrap().unwrap();
        assert_eq!((kept.complete, kept.entries), (false, entries), "{method}");
        assert_eq!(shown(&mut session), before);
        let [job, ..] = &kept.awaits[..] else {
            panic!("no index job is awaited: {kept:?}");
        };
        let again = session.fill_list(list).unwrap().unwrap();
        assert_eq!(again.awaits, kept.awaits, "started once");

        session.wait_job(job, None).unwrap();
        double.release();
        if let Some(provider) = kept.awaits.get(1) {
            session.wait_job(provider, None).unwrap();
        }
        let filled = session.fill_list(list).unwrap().unwrap();
        assert!(filled.complete, "{method}");
        assert_eq!(filled.awaits, [""; 0]);
    }
}

/// The provider had nothing to say, and another project's index is the
/// one there: the entries of the first index stay.
#[test]
fn a_later_answer_does_not_take_entries_when_another_project_is_indexed() {
    let scratch = Scratch::new("fill-later-other");
    let double = Double::new(true);
    let (mut session, source) = unindexed(&scratch, Some(&double));
    call(
        &mut session,
        "doc.close",
        json!({"path": scratch.path("tools/run.py")}),
    );
    source.release();
    sym_support::index_root(&mut session, &scratch.root());
    let first = ask(&mut session, "sym.definition", "dispatch");
    let before = shown(&mut session);
    assert_eq!(before.len(), 2);
    index_the_other(&mut session, &scratch);

    double.release();
    session.wait_job(&job_of(&first), None).unwrap();

    assert_eq!(shown(&mut session), before);
}

#[test]
fn nothing_is_kept_of_a_list_that_was_closed() {
    let scratch = Scratch::new("fill-closed");
    let (mut session, source) = unindexed(&scratch, None);
    ask(&mut session, "sym.references", "handle");
    call(&mut session, "doc.close", json!({}));
    finish_index(&mut session, &source);
    assert!(session.fill_list(REFERENCES).is_none());
}
