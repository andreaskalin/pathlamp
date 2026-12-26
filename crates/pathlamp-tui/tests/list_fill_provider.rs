//! A list of callers that waits for the index and for a provider whose
//! answer comes later: it is filled in by each as it is ready, and the
//! provider is asked once. The provider is a test double that the test
//! holds; no external program is started. See `list_fill_common`.

mod list_fill_common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use list_fill_common::*;
use pathlamp_index::{Answer, Hint, Provider, Query, Tier};
use pathlamp_model::{SymbolKind, SymbolRole};
use serde_json::json;

/// A tier 2 double that says, once released, that `last` in `zz.rs`
/// calls whatever is asked about.
#[derive(Default)]
struct Double {
    runs: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Double {
    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }
}

impl Provider for Double {
    fn name(&self) -> &'static str {
        "double"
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
        Ok(vec![Hint {
            path: "zz.rs".to_owned(),
            line: 1,
            col: None,
            name: "last".to_owned(),
            kind: SymbolKind::Function,
            role: SymbolRole::Definition,
            indexed_at: None,
        }])
    }
}

#[test]
fn a_list_is_filled_in_by_the_index_and_then_by_a_provider_asked_once() {
    let mut f = two_open();
    if !f.has_extents() {
        return;
    }
    let double = Arc::new(Double::default());
    f.view.session_mut().add_symbol_provider(double.clone());
    let before = f.history_len();
    f.command("sym.callers name=helper");
    f.keys(&["j"]);
    f.until_indexed();
    assert_lines(&f.lines(), &["main.rs:4:", "other.rs:2:", "zz.rs:2:"]);
    assert_eq!(f.here().1, 3);
    assert!(!f.status().contains("indexed"), "{}", f.status());

    f.keys(&["k", "j"]);
    double.release();
    f.until_indexed();
    assert_lines(&f.lines(), &["zz.rs:2:"]);
    assert_eq!(f.current(), list("callers", "helper"));
    assert!(f.cursor_text().starts_with("zz.rs:2:"));
    assert!(f.screen()[1].contains("zz.rs:2:"), "{:?}", f.screen());
    let status = f.status();
    assert!(
        status.contains("double") && status.contains("1 caller"),
        "{status}"
    );
    assert_eq!(double.runs.load(Ordering::SeqCst), 1);
    assert_eq!(f.history_len(), before + 1);
    ok(&mut f.view, "nav.back", json!({}));
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
}

/// The list left while the provider is still asked stays left.
#[test]
fn a_list_left_before_the_provider_answers_stays_left() {
    let mut f = two_open();
    let double = Arc::new(Double::default());
    f.view.session_mut().add_symbol_provider(double.clone());
    f.command("sym.definition name=main");
    f.until_indexed();
    assert_eq!(f.current(), list("definition", "main"));
    f.command("nav.back");
    double.release();
    f.until_indexed();
    assert_eq!(f.here(), ("main.rs".to_owned(), 4));
    assert!(!f.status().contains("double"), "{}", f.status());
}

/// Another question took the provider's place: it has not answered, and
/// the list does not say that it is whole.
#[test]
fn a_provider_that_was_cancelled_has_not_answered() {
    let mut f = two_open();
    let double = Arc::new(Double::default());
    f.view.session_mut().add_symbol_provider(double.clone());
    f.command("sym.definition name=main");
    f.later("sym.definition", json!({"name": "nosuch"}));
    let indexes = |job: &serde_json::Value| job["command"] == "sym.index";
    while ok(&mut f.view, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|job| indexes(job) && job["state"] == "running")
    {
        std::thread::yield_now();
    }
    double.release();
    assert_eq!(f.current(), list("definition", "main"));
    assert_lines(&f.lines(), &["main.rs:3:", "other.rs:6:", "zz.rs:5:"]);
    assert!(!f.status().contains("indexed:"), "{}", f.status());
}
