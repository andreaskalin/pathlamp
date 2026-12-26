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
    runs: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Double {
    fn new(fails: bool) -> Arc<Double> {
        Arc::new(Double {
            fails,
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
            Query::Definitions(_) => Answer::Later,
            _ => Answer::None,
        }
    }

    fn later(&self, _query: &Query) -> Result<Vec<Hint>, String> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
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
