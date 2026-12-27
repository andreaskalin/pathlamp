//! What the answers about a name cost when a file of the project is made
//! for it, with the name very many times on one line. All of it is on the
//! main loop. Story
//! tags-and-ignores-in-bounds, found by the review.
#![cfg(unix)]

mod common;
mod project_files_common;

use project_files_common::Project;
use serde_json::{Value, json};

/// The largest file that is read to find the name of a tag in it.
const LARGEST: usize = 8 * 1024 * 1024;

/// A project whose `tags` names line 1 of `one.c`, which has `text`.
fn tagged(text: &str) -> Project {
    let project = Project::new();
    project.write("project/tags", "helper\tone.c\t1;\"\tf\n");
    project.write("project/one.c", text);
    project
}

/// The column of the one place that `sym.definition` and `sym.search`
/// give for `helper`.
#[track_caller]
fn column(project: &Project) -> u64 {
    let (answers, ended) = project.batch(&[
        ("sym.definition", json!({"name": "helper"})),
        ("sym.search", json!({"name": "helper"})),
    ]);
    assert_eq!(ended.stderr, "");
    let places = [
        &answers[0]["result"]["candidates"],
        &answers[1]["result"]["symbols"],
    ];
    let columns = places.map(|places| {
        assert_eq!(places.as_array().map(Vec::len), Some(1), "{answers:?}");
        places[0]["location"]["pos"]["col"].as_u64().unwrap()
    });
    assert_eq!(columns[0], columns[1]);
    columns[0]
}

/// Counted from the start of the line for each place, the columns take
/// minutes.
#[test]
fn a_name_a_million_times_on_one_line_is_answered() {
    let text = "helper ".repeat(LARGEST / 7);
    assert_eq!(column(&tagged(&text)), 1);
}

/// The only place that is the name alone comes last.
#[test]
fn guard_a_name_after_a_million_longer_ones_is_answered() {
    let longer = "helpers ".repeat(LARGEST / 8 - 1);
    let text = format!("{longer}helper");
    assert_eq!(column(&tagged(&text)), longer.len() as u64 + 1);
}

#[test]
fn guard_the_column_of_a_name_is_counted_in_characters() {
    for (line, col) in [
        ("helper helper\n", 1),
        ("\u{e9}\u{1f600} helper(helper)\n", 4),
        ("\u{e9}helper helper_ \u{4e16} helper\n", 19),
        ("\thelper\r\n", 2),
    ] {
        assert_eq!(column(&tagged(line)), col, "{line:?}");
    }
}

/// `one.rs` with `functions` functions that each call `helper` a hundred
/// times, and the project's index in the cache.
fn calling(function: &str, functions: usize) -> Project {
    let project = Project::new();
    let calls = "helper();\n".repeat(100);
    let body = format!("fn {function}() {{\n{calls}}}\n").repeat(functions);
    project.write("project/one.rs", &format!("fn helper() {{}}\n{body}"));
    let indexed = project.pathlamp(&["run", "--wait", "sym.index"], "");
    assert_eq!(indexed.result()["files"], 1);
    project
}

/// The entries in the list of results of `command` for `name`.
#[track_caller]
fn entries(project: &Project, command: &str, name: &str) -> usize {
    let ended = project.pathlamp(&["run", command, &format!("name={name}")], "");
    let result: Value = ended.result();
    assert_eq!(result["complete"], true, "{}", ended.stdout);
    result["document"]["blocks"].as_array().unwrap().len()
}

#[test]
fn guard_the_callers_and_callees_of_a_name_are_listed() {
    if !cfg!(feature = "tree-sitter") {
        // No extents without the tree-sitter source: nothing to list.
        return;
    }
    let project = calling("caller", 100);
    assert!(entries(&project, "sym.callers", "helper") >= 200);
    assert!(entries(&project, "sym.callees", "caller") >= 200);
}
