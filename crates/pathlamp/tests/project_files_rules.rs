//! What an ignore file may cost: a line that is too long or has too many
//! braces is passed over and the other lines hold, and a file or many
//! files full of star patterns take neither the memory nor the time.
//! Story project-files-looked-at-first, settled after the review.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::time::Duration;

use project_files_common::{Ended, LIMIT, Project};
use serde_json::{Value, json};

/// The most bytes of an ignore file that is read.
const MOST: usize = 128 * 1024;

/// The most bytes of a line that is a rule.
const LONGEST_LINE: usize = 4096;

/// The most open braces of a line that is a rule.
const MOST_BRACES: usize = 32;

const IGNORE_FILES: [&str; 3] = [".gitignore", ".ignore", ".git/info/exclude"];

/// A project of four files, whose ignore file `name` names the first and
/// the last on lines of their own, with `line` between.
fn project(name: &str, line: &str) -> Project {
    let project = Project::new();
    for file in ["first.rs", "kept.rs", "last.rs", "middle.rs"] {
        project.write(&format!("project/{file}"), "fn main() {}\n");
    }
    project.write(
        &format!("project/{name}"),
        &format!("first.rs\n{line}\nlast.rs\n"),
    );
    project
}

fn paths_in(list: &Value) -> Vec<String> {
    let mut paths: Vec<String> = list
        .as_array()
        .unwrap_or_else(|| panic!("{list}"))
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect();
    paths.sort();
    paths
}

fn finder_within(project: &Project, most: Duration) -> (Vec<String>, Ended) {
    let args = ["run", "--wait", "search.files", "pattern="];
    let ended = project.pathlamp_within(most, &args, "", None);
    (paths_in(&ended.result()["matches"]), ended)
}

fn finder(project: &Project) -> Vec<String> {
    finder_within(project, LIMIT).0
}

/// A pattern of `bytes` bytes that matches `middle.rs`.
fn long(bytes: usize) -> String {
    let line = format!("{{middle.rs,{}}}", "z".repeat(bytes - 12));
    assert_eq!(line.len(), bytes);
    line
}

/// A pattern with `count` open braces, one in the other, that matches
/// `middle.rs`.
fn nested(count: usize) -> String {
    format!(
        "{{middle.rs,{}{}",
        "{z,".repeat(count - 1),
        "}".repeat(count)
    )
}

/// The same with the braces beside each other.
fn beside_each_other(count: usize) -> String {
    format!("{{middle.rs,{}}}", "{z}".repeat(count - 1))
}

#[test]
fn a_line_that_is_too_long_is_passed_over_and_the_rest_holds() {
    for name in IGNORE_FILES {
        let found = finder(&project(name, &long(LONGEST_LINE + 1)));
        assert_eq!(found, ["kept.rs", "middle.rs"], "{name}");
    }
}

#[test]
fn a_line_with_too_many_braces_is_passed_over_and_the_rest_holds() {
    for name in IGNORE_FILES {
        for line in [nested(MOST_BRACES + 1), beside_each_other(MOST_BRACES + 1)] {
            let found = finder(&project(name, &line));
            assert_eq!(found, ["kept.rs", "middle.rs"], "{name}: {line}");
        }
    }
}

/// As many as the file has room for: the stack ends in the reading of
/// the pattern.
#[test]
fn braces_16_000_deep_do_not_end_the_program() {
    let line = "{a,".repeat(16_000) + &"}".repeat(16_000);
    for name in IGNORE_FILES {
        let project = project(name, &line);
        assert_eq!(finder(&project), ["kept.rs", "middle.rs"], "{name}");
        let list = format!("path={}", project.root.display());
        let listed = project.pathlamp(&["run", "fs.list", &list, "ignore=true"], "");
        assert_eq!(listed.result()["entries"].as_array().unwrap().len(), 2);
        // This one is read on the main loop.
        let document = project.root.join("kept.rs");
        let (answers, _) = project.batch(&[
            ("doc.open", json!({ "path": document })),
            ("search.tree", json!({"pattern": "main"})),
        ]);
        assert!(answers[1]["error"].is_null(), "{}", answers[1]);
    }
}

/// `line` as often as `bytes` bytes have room for.
fn full_of(line: &str, bytes: usize) -> String {
    format!("{line}\n").repeat(bytes / (line.len() + 1))
}

const STARS: &str = "*a*b*c*d*e*f*g";

/// Compiled, 1 MB of these takes more than the child may have.
#[test]
fn a_file_of_1_mb_of_star_patterns_is_left_out() {
    for line in [STARS, "*"] {
        let project = project(".gitignore", "");
        project.write("project/.gitignore", &full_of(line, 1_000_000));
        let (found, ended) = finder_within(&project, LIMIT);
        assert_eq!(found, ["first.rs", "kept.rs", "last.rs", "middle.rs"]);
        ended.assert_names_once(&project.root.join(".gitignore"));
    }
}

// What stays as it is.

#[test]
fn guard_a_line_at_the_limits_is_a_rule() {
    for name in IGNORE_FILES {
        for line in [
            long(LONGEST_LINE),
            nested(MOST_BRACES),
            beside_each_other(MOST_BRACES),
        ] {
            assert_eq!(finder(&project(name, &line)), ["kept.rs"], "{name}: {line}");
        }
    }
}

/// In the memory and the time that a child here may have.
#[test]
fn guard_a_file_at_the_limit_full_of_star_patterns_does_not_hold_a_walk() {
    let project = project(".gitignore", "");
    project.write("project/.gitignore", &full_of(STARS, MOST));
    assert_eq!(finder(&project).len(), 4);
}

/// 65,536 rules, of which one is enough to leave everything out: more
/// than the `ignore` crate makes one set of (story
/// tags-and-ignores-in-bounds).
#[test]
fn a_file_at_the_limit_full_of_stars_leaves_everything_out() {
    let project = project(".gitignore", "");
    project.write("project/.gitignore", &full_of("*", MOST));
    let (found, ended) = finder_within(&project, LIMIT);
    assert_eq!(found, [""; 0]);
    ended.assert_names_once(&project.root.join(".gitignore"));
}

/// 20 directories, beside each other and then one in the other, with
/// such a file in each. The time is for a build without optimisation on
/// a busy machine; the memory does not grow with the directories.
#[test]
fn guard_20_directories_with_a_file_at_the_limit_each() {
    let text = full_of(STARS, MOST);
    let beside: Vec<String> = (0..20).map(|n| format!("d{n}")).collect();
    let nested: Vec<String> = (1..=20).map(|n| vec!["d"; n].join("/")).collect();
    for dirs in [beside, nested] {
        let project = Project::new();
        for dir in &dirs {
            project.write(&format!("project/{dir}/a.rs"), "fn main() {}\n");
            project.write(&format!("project/{dir}/.gitignore"), &text);
        }
        let (found, _) = finder_within(&project, Duration::from_secs(90));
        assert_eq!(found.len(), 20);
    }
}
