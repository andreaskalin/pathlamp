//! `search.tree` and the option `search.max_file_size`: a file over it
//! is not opened, the job's result counts it as `skipped_large`, and the
//! results document says so. A pattern that can match a newline finds
//! its match across lines, in a file under the limit.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(60);
const MIB: usize = 1 << 20;

/// A temporary directory with a `.git`, removed when dropped.
struct Tree(PathBuf);

impl Tree {
    fn new() -> Tree {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-search-max-size-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        Tree(fs::canonicalize(dir).unwrap())
    }

    /// A text file of about `size` bytes with `needle` on its first line.
    fn file(&self, name: &str, size: usize) {
        let mut text = String::from("needle\n");
        while text.len() < size {
            text.push_str("filler filler filler filler\n");
        }
        fs::write(self.0.join(name), text).unwrap();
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

fn set(session: &mut Session, limit: u64) {
    call(
        session,
        "config.set",
        json!({"name": "search.max_file_size", "value": limit}),
    );
}

/// Searches `tree` for `pattern` (a regex) and gives the job's result
/// and the lines of the results document.
fn search(session: &mut Session, tree: &Tree, pattern: &str) -> (Value, Vec<String>) {
    let handle = call(
        session,
        "search.tree",
        json!({
            "pattern": pattern,
            "mode": "regex",
            "path": tree.0.to_string_lossy(),
        }),
    );
    let job = handle_job(&handle).unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let text = call(session, "doc.text", json!({}));
    let lines = text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect();
    (result, lines)
}

#[test]
fn the_limit_is_8_mib_by_default_and_0_is_allowed() {
    let mut session = Session::new();
    let value = call(
        &mut session,
        "config.get",
        json!({"name": "search.max_file_size"}),
    );
    assert_eq!(value, 8 * MIB);
    set(&mut session, 0);
    assert_eq!(
        call(
            &mut session,
            "config.get",
            json!({"name": "search.max_file_size"})
        ),
        0
    );
}

#[test]
fn a_file_over_the_limit_is_counted_and_the_results_document_says_so() {
    let tree = Tree::new();
    tree.file("small.rs", 100);
    tree.file("big.rs", MIB + MIB / 2);
    let mut session = Session::new();
    set(&mut session, MIB as u64);
    let (result, lines) = search(&mut session, &tree, "needle");
    assert_eq!(result["skipped_large"], 1);
    assert_eq!(result["searched"], 1);
    assert_eq!(result["files"].as_array().unwrap().len(), 1);
    assert_eq!(
        lines.last().unwrap(),
        "1 file over 1 MiB not searched",
        "{lines:?}"
    );
}

#[test]
fn the_notice_counts_the_files_and_the_default_limit_is_named_in_mib() {
    let tree = Tree::new();
    tree.file("a.rs", 9 * MIB);
    tree.file("b.rs", 9 * MIB);
    tree.file("c.rs", 100);
    let mut session = Session::new();
    let (result, lines) = search(&mut session, &tree, "needle");
    assert_eq!(result["skipped_large"], 2);
    assert_eq!(lines.last().unwrap(), "2 files over 8 MiB not searched");
}

#[test]
fn a_limit_that_is_no_whole_mib_is_named_in_bytes() {
    let tree = Tree::new();
    tree.file("big.rs", 3000);
    let mut session = Session::new();
    set(&mut session, 2000);
    let (_, lines) = search(&mut session, &tree, "needle");
    assert_eq!(lines.last().unwrap(), "1 file over 2000 bytes not searched");
}

#[test]
fn a_search_that_skips_nothing_has_no_notice_and_counts_zero() {
    let tree = Tree::new();
    tree.file("a.rs", 100);
    let mut session = Session::new();
    let (result, lines) = search(&mut session, &tree, "needle");
    assert_eq!(result["skipped_large"], 0);
    assert!(
        !lines.iter().any(|l| l.contains("not searched")),
        "{lines:?}"
    );
}

#[test]
fn a_limit_of_0_searches_every_file() {
    let tree = Tree::new();
    tree.file("big.rs", 9 * MIB);
    let mut session = Session::new();
    set(&mut session, 0);
    let (result, lines) = search(&mut session, &tree, "needle");
    assert_eq!(result["skipped_large"], 0);
    assert_eq!(result["matches"], 1);
    assert!(
        !lines.iter().any(|l| l.contains("not searched")),
        "{lines:?}"
    );
}

#[test]
fn a_pattern_that_matches_a_newline_finds_its_match_across_lines() {
    let tree = Tree::new();
    fs::write(tree.0.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let mut session = Session::new();
    let (result, lines) = search(&mut session, &tree, r"one\s+two");
    assert_eq!(result["matches"], 2);
    assert!(lines.iter().any(|l| l == "  1: one"), "{lines:?}");
    assert!(lines.iter().any(|l| l == "  2: two"), "{lines:?}");
}

#[test]
fn both_notices_end_a_capped_search_that_skipped_files() {
    let tree = Tree::new();
    // The big file comes first in walk order, so it is met before the cap.
    tree.file("a.rs", MIB + MIB / 2);
    fs::write(tree.0.join("b.rs"), "needle\nneedle\nneedle\n").unwrap();
    let mut session = Session::new();
    set(&mut session, MIB as u64);
    call(
        &mut session,
        "config.set",
        json!({"name": "search.result_cap", "value": 2}),
    );
    let (result, lines) = search(&mut session, &tree, "needle");
    assert_eq!(result["capped"], true);
    let tail = &lines[lines.len() - 2..];
    assert_eq!(
        tail,
        [
            "not listed: more than 2 matches",
            "1 file over 1 MiB not searched"
        ],
        "{lines:?}"
    );
}
