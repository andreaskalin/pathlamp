//! A line of an ignore file that is not UTF-8 ends nothing: the commands
//! leave out what the rules before and after it name. Story
//! ignore-line-not-utf8.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs;

use project_files_common::Project;
use serde_json::{Value, json};

/// A project of three directories with a document each, whose ignore file
/// `name` names the first and the last, with a line in Latin-1 between.
fn project(name: &str) -> Project {
    let project = Project::new();
    for dir in ["first", "kept", "last"] {
        project.write(&format!("project/{dir}/a.md"), "needle\n");
    }
    // Makes the directory.
    project.write(&format!("project/{name}"), "");
    fs::write(project.root.join(name), b"first\nr\xe4ka\nlast\n").unwrap();
    project
}

fn strings<'a>(list: &'a Value, field: &str) -> Vec<&'a str> {
    let list = list.as_array().unwrap_or_else(|| panic!("{list}"));
    let string = |entry: &'a Value| entry[field].as_str().unwrap();
    list.iter().map(string).collect()
}

#[test]
fn the_commands_leave_out_what_the_rules_around_the_line_name() {
    for name in [".gitignore", ".ignore", ".git/info/exclude"] {
        let project = project(name);
        let ended = project.pathlamp(&["run", "--wait", "search.tree", "pattern=needle"], "");
        assert_eq!(
            strings(&ended.result()["files"], "path"),
            ["kept/a.md"],
            "{name}"
        );
        assert_eq!(ended.stderr, "", "{name}");
        let ended = project.pathlamp(&["run", "--wait", "search.files", "pattern="], "");
        assert_eq!(
            strings(&ended.result()["matches"], "path"),
            ["kept/a.md"],
            "{name}"
        );
        let path = format!("path={}", project.root.display());
        let ended = project.pathlamp(&["run", "--wait", "fs.list", &path, "ignore=true"], "");
        assert_eq!(
            strings(&ended.result()["entries"], "name"),
            ["kept"],
            "{name}"
        );
    }
}

/// A search from a document in a directory that is left out searches that
/// directory too.
#[test]
fn a_search_from_a_document_that_a_later_rule_leaves_out_has_its_directory() {
    for name in [".gitignore", ".ignore", ".git/info/exclude"] {
        let project = project(name);
        let document = project.root.join("last/a.md");
        let (result, _) = project.batch_with_job(&[
            ("doc.open", json!({ "path": document })),
            ("search.tree", json!({"pattern": "needle"})),
        ]);
        assert_eq!(
            strings(&result["files"], "path"),
            ["kept/a.md", "last/a.md"],
            "{name}"
        );
        assert!(!result["also"].is_null(), "{name}: {result}");
    }
}
