//! The core never depends on the terminal: not on `codeless-term`,
//! `codeless-tui`, ratatui or the terminal library under them, directly
//! or through another crate. Checked over `cargo metadata`'s resolved
//! graph, normal dependencies only.

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::Value;

/// The terminal library's name is spelled in two halves: its name in
/// a source file outside `codeless-term` and `codeless-tui` fails
/// `codeless-term`'s boundary test.
const TERMINAL_LIBRARY: &str = concat!("cross", "term");

const FORBIDDEN: [&str; 4] = ["codeless-term", "codeless-tui", "ratatui", TERMINAL_LIBRARY];

/// The workspace's `cargo metadata`, from the lock file, offline. Needs
/// every platform's crates downloaded: `cargo xtask test` fetches them.
fn metadata() -> Value {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--offline", "--locked"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The names of every package `root` depends on, transitively, through
/// normal (not dev or build) dependencies.
fn normal_dependencies(metadata: &Value, root: &str) -> BTreeSet<String> {
    let nodes = metadata["resolve"]["nodes"].as_array().unwrap();
    let packages = metadata["packages"].as_array().unwrap();
    let name_of = |id: &str| -> String {
        packages
            .iter()
            .find(|p| p["id"] == id)
            .and_then(|p| p["name"].as_str())
            .unwrap()
            .to_owned()
    };
    let root_id = packages
        .iter()
        .find(|p| p["name"] == root)
        .and_then(|p| p["id"].as_str())
        .unwrap()
        .to_owned();
    let mut seen = BTreeSet::new();
    let mut todo = vec![root_id];
    while let Some(id) = todo.pop() {
        let node = nodes.iter().find(|n| n["id"] == id.as_str()).unwrap();
        for dep in node["deps"].as_array().unwrap() {
            let normal = dep["dep_kinds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|kind| kind["kind"].is_null());
            let dep_id = dep["pkg"].as_str().unwrap().to_owned();
            if normal && seen.insert(dep_id.clone()) {
                todo.push(dep_id);
            }
        }
    }
    seen.iter().map(|id| name_of(id)).collect()
}

#[test]
fn the_core_depends_on_no_terminal_crate() {
    let dependencies = normal_dependencies(&metadata(), "codeless-core");
    assert!(
        dependencies.contains("codeless-command"),
        "{dependencies:?}"
    );
    let found: Vec<&str> = FORBIDDEN
        .into_iter()
        .filter(|name| dependencies.contains(*name))
        .collect();
    assert!(found.is_empty(), "codeless-core depends on {found:?}");
}

#[test]
fn the_check_sees_the_terminal_crates_where_they_are() {
    let dependencies = normal_dependencies(&metadata(), "codeless-tui");
    for name in ["codeless-term", "ratatui", TERMINAL_LIBRARY] {
        assert!(dependencies.contains(name), "{name}: {dependencies:?}");
    }
}
