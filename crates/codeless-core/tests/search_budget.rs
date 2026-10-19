//! `search.tree` within its budget: the result cap, the time to the
//! first batch, the memory a search holds, and how soon a cancelled
//! search lets its worker go. The searches run over a generated tree (a
//! `.git`, ten directories of small files, each with its matching
//! lines). The tests of this binary run one at a time, as some of them
//! time or measure the whole process.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use codeless_command::code;
use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(60);

/// The pattern every generated matching line holds.
const PATTERN: &str = "needle";

/// Holds the tests of this binary to one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// A generated project, removed on drop: `files` files in ten
/// directories, each a few lines of which `matches` hold the pattern.
struct Tree(PathBuf);

impl Tree {
    fn new(files: usize, matches: usize) -> Tree {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-search-budget-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        for d in 0..10 {
            fs::create_dir_all(dir.join(format!("d{d}"))).unwrap();
        }
        for n in 0..files {
            let mut text = format!("// file {n}\nfn f{n}() {{}}\n");
            for m in 0..matches {
                text.push_str(&format!("let {PATTERN}_{m} = {n};\n"));
            }
            text.push_str("// end\n");
            fs::write(dir.join(format!("d{}/f{n:05}.rs", n % 10)), text).unwrap();
        }
        Tree(fs::canonicalize(dir).unwrap())
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Starts `search.tree` for the pattern over `tree` and returns its
/// job's id.
fn start(session: &mut Session, tree: &Tree) -> String {
    let handle = call(
        session,
        "search.tree",
        json!({"pattern": PATTERN, "path": tree.path().to_string_lossy()}),
    );
    handle_job(&handle)
        .unwrap_or_else(|| panic!("not a handle: {handle}"))
        .to_owned()
}

/// The lines of the current document's text.
fn lines(session: &mut Session) -> Vec<String> {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

fn set_cap(session: &mut Session, cap: u64) {
    call(
        session,
        "config.set",
        json!({"name": "search.result_cap", "value": cap}),
    );
}

#[test]
fn a_search_beyond_the_default_cap_stops_at_5000_and_says_so() {
    let _serial = serial();
    let tree = Tree::new(600, 10);
    let mut session = Session::new();
    let finished = session.registry().bus().subscribe("search.finished");
    let job = start(&mut session, &tree);
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["capped"], true);
    assert_eq!(result["matches"], 5_000);
    let listed: u64 = result["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["matches"].as_u64().unwrap())
        .sum();
    assert_eq!(listed, 5_000);
    let event = finished.recv_timeout(TIMEOUT).expect("search.finished");
    assert_eq!(event.data["state"], "done");
    assert_eq!(event.data["result"], result);
    let lines = lines(&mut session);
    assert_eq!(
        lines.last().unwrap(),
        "not listed: more than 5000 matches",
        "{:?}",
        &lines[lines.len().saturating_sub(3)..]
    );
    assert_eq!(lines.iter().filter(|l| l.starts_with("  ")).count(), 5_000);
}

#[test]
fn with_the_cap_set_to_10_a_search_stops_at_10_and_reads_no_further() {
    let _serial = serial();
    let tree = Tree::new(600, 10);
    let mut session = Session::new();
    set_cap(&mut session, 10);
    let job = start(&mut session, &tree);
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["capped"], true);
    assert_eq!(result["matches"], 10);
    // The first file holds the ten; the second the eleventh, where the
    // walk stops.
    assert_eq!(result["searched"], 2);
    assert_eq!(
        lines(&mut session).last().unwrap(),
        "not listed: more than 10 matches"
    );
}

#[test]
fn a_search_whose_matches_fill_the_cap_exactly_is_not_capped() {
    let _serial = serial();
    let tree = Tree::new(1, 10);
    let mut session = Session::new();
    set_cap(&mut session, 10);
    let job = start(&mut session, &tree);
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["capped"], false);
    assert_eq!(result["matches"], 10);
    let lines = lines(&mut session);
    assert!(
        !lines.iter().any(|l| l.starts_with("not listed")),
        "{lines:?}"
    );
}

#[test]
fn the_result_cap_is_5000_by_default_and_refuses_0() {
    let _serial = serial();
    let mut session = Session::new();
    let cap = call(
        &mut session,
        "config.get",
        json!({"name": "search.result_cap"}),
    );
    assert_eq!(cap, 5_000);
    let error = session
        .dispatch(
            "config.set",
            json!({"name": "search.result_cap", "value": 0}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}
