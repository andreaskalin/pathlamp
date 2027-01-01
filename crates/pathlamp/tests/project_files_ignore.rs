//! A `.gitignore`, an `.ignore` or a `.git/info/exclude` that is no
//! ordinary file of a sensible size, in the project, below or above it,
//! is not read: a search, the file finder, the symbol index and a
//! directory list answer at once, the rules of the other files hold, and
//! one message names the file that was left out. Story
//! project-files-looked-at-first.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use project_files_common::{Behind, Ended, Project};
use serde_json::{Value, json};

/// The ignore files, relative to the directory above the project, each
/// with the file of the project that it alone leaves out.
const FILES: [(&str, &str); 7] = [
    (".gitignore", "up_git.rs"),
    (".ignore", "up_plain.rs"),
    ("project/.gitignore", "git.rs"),
    ("project/.ignore", "plain.rs"),
    ("project/.git/info/exclude", "exclude.rs"),
    ("project/sub/.gitignore", "sub/sub_git.rs"),
    ("project/sub/.ignore", "sub/sub_plain.rs"),
];

/// The files of the project that no rule names.
const KEPT: [&str; 2] = ["a.rs", "sub/b.rs"];

/// The name of a file, which is its rule too.
fn rule(file: &str) -> &str {
    file.rsplit('/').next().unwrap()
}

fn project() -> Project {
    let project = Project::new();
    for (name, ignored) in FILES {
        project.write(name, &format!("{}\n", rule(ignored)));
        project.write(&format!("project/{ignored}"), "fn main() {}\n");
    }
    for kept in KEPT {
        project.write(&format!("project/{kept}"), "fn main() {}\n");
    }
    project
}

/// The files of the project that are found when the ignore files
/// `left_out` say nothing, sorted.
fn found_without(left_out: &[&str]) -> Vec<String> {
    let freed = FILES
        .iter()
        .filter(|(name, _)| left_out.contains(name))
        .map(|(_, ignored)| *ignored);
    let mut found: Vec<String> = KEPT.into_iter().chain(freed).map(str::to_owned).collect();
    found.sort();
    found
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

fn searched(project: &Project) -> (Vec<String>, Ended) {
    let ended = project.pathlamp(&["run", "--wait", "search.tree", "pattern=main"], "");
    (paths_in(&ended.result()["files"]), ended)
}

fn finder(project: &Project) -> (Vec<String>, Ended) {
    let ended = project.pathlamp(&["run", "--wait", "search.files", "pattern="], "");
    (paths_in(&ended.result()["matches"]), ended)
}

/// The Rust files `fs.list` gives of the project's directory `dir`,
/// which is empty or ends with a slash, relative to the project.
fn listed(project: &Project, dir: &str) -> (Vec<String>, Ended) {
    let path = format!("path={}", project.root.join(dir).display());
    let ended = project.pathlamp(&["run", "--wait", "fs.list", &path, "ignore=true"], "");
    let mut names: Vec<String> = ended.result()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| format!("{dir}{}", entry["name"].as_str().unwrap()))
        .filter(|name| name.ends_with(".rs"))
        .collect();
    names.sort();
    (names, ended)
}

/// What a project whose ignore files `names` are `behind` answers: each
/// is left out and named once, and every other rule holds.
#[track_caller]
fn left_out(names: &[&str], behind: Behind) {
    let expected = found_without(names);
    type Command = fn(&Project) -> (Vec<String>, Ended);
    let commands: [(&str, Command); 3] = [
        ("search.tree", searched),
        ("search.files", finder),
        ("fs.list", |project| listed(project, "sub/")),
    ];
    for (command, run) in commands {
        // Of its own: a pipe's writer waits for one reader only.
        let mut project = project();
        let paths: Vec<PathBuf> = names.iter().map(|n| project.put(n, behind)).collect();
        let (found, ended) = run(&project);
        let mut expected = expected.clone();
        if command == "fs.list" {
            expected.retain(|file| file.starts_with("sub/"));
        }
        assert_eq!(found, expected, "{command}, {names:?} left out");
        project.assert_no_pipe_was_opened();
        for path in &paths {
            ended.assert_names_once(path);
        }
    }
}

/// Every one of the ignore files alone, then all of them.
#[track_caller]
fn left_out_wherever_it_is(behind: Behind) {
    for (name, _) in FILES {
        left_out(&[name], behind);
    }
    left_out(&FILES.map(|(name, _)| name), behind);
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_to_dev_zero_is_left_out() {
    left_out_wherever_it_is(Behind::Zero);
}

#[test]
fn a_link_to_the_terminal_is_left_out() {
    left_out_wherever_it_is(Behind::Terminal);
}

#[test]
fn a_pipe_is_left_out() {
    left_out_wherever_it_is(Behind::Pipe);
}

#[test]
fn a_link_to_a_pipe_is_left_out() {
    left_out_wherever_it_is(Behind::LinkToPipe);
}

#[test]
fn a_file_of_100_mb_is_left_out() {
    left_out_wherever_it_is(Behind::Huge);
}

#[test]
fn the_symbol_index_leaves_them_out() {
    for &behind in Behind::REFUSED {
        let mut project = project();
        let names = [FILES[0].0, FILES[2].0, FILES[4].0, FILES[6].0];
        let paths = names.map(|name| project.put(name, behind));
        let ended = project.pathlamp(&["run", "--wait", "sym.index"], "");
        let files = found_without(&names).len();
        assert_eq!(ended.result()["files"], files, "{behind:?}");
        project.assert_no_pipe_was_opened();
        for path in &paths {
            ended.assert_names_once(path);
        }
    }
}

/// The job of a search with a document open looks first whether an
/// ignored directory holds the document, which reads the rules another
/// way (`ignored_ancestor`). The files from the project's root down to
/// the document are read there. Nothing need be said before the job has
/// finished: a batch that ends sooner has no answer either.
#[test]
fn a_search_from_a_document_leaves_them_out() {
    for &behind in Behind::REFUSED {
        for (name, _) in &FILES[2..] {
            let mut project = project();
            let path = project.put(name, behind);
            let document = project.root.join("sub/b.rs");
            let (result, ended) = project.batch_with_job(&[
                ("doc.open", json!({ "path": document })),
                ("search.tree", json!({"pattern": "main"})),
            ]);
            assert_eq!(paths_in(&result["files"]), found_without(&[name]));
            project.assert_no_pipe_was_opened();
            ended.assert_names_once(&path);
        }
    }
}

#[test]
fn the_message_comes_once_in_a_session_and_not_for_each_list() {
    let mut project = project();
    let path = project.put("project/.gitignore", Behind::Pipe);
    let list = |dir: &str| {
        let path = project.root.join(dir);
        ("fs.list", json!({"path": path, "ignore": true}))
    };
    let (answers, ended) = project.batch_with_jobs(&[list(""), list("sub"), list("")]);
    for answer in &answers {
        assert!(answer["entries"].is_array(), "{answer}");
    }
    project.assert_no_pipe_was_opened();
    ended.assert_names_once(&path);
}

/// The most bytes of an ignore file that is read.
const MOST: usize = 128 * 1024;

/// `rules` made `size` bytes long by comments before them.
fn padded(rules: &str, size: usize) -> String {
    let mut all = "#\n".repeat((size - rules.len()) / 2);
    if all.len() + rules.len() < size {
        all.insert(0, '#');
    }
    all.push_str(rules);
    assert_eq!(all.len(), size);
    all
}

#[test]
fn a_file_just_over_128_kib_is_left_out_whole() {
    for (name, ignored) in FILES {
        let project = project();
        // The rule comes first: it does not hold either.
        let first = format!("{}\n", rule(ignored));
        let text = first.clone() + &padded("", MOST + 1 - first.len());
        project.write(name, &text);
        let (found, ended) = finder(&project);
        assert_eq!(found, found_without(&[name]), "{name}");
        ended.assert_names_once(&project.up.join(name));
    }
}

// What stays as it is.

#[test]
fn guard_every_rule_holds_when_each_file_is_an_ordinary_one() {
    let project = project();
    for (found, ended) in [searched(&project), finder(&project)] {
        assert_eq!(found, found_without(&[]));
        assert_eq!(ended.stderr, "");
    }
    assert_eq!(listed(&project, "").0, ["a.rs"]);
    assert_eq!(listed(&project, "sub/").0, ["sub/b.rs"]);
}

#[test]
fn guard_a_file_of_128_kib_is_read_to_its_end() {
    for (name, ignored) in FILES {
        let project = project();
        let rule = format!("{}\n", rule(ignored));
        project.write(name, &padded(&rule, MOST));
        let (found, ended) = finder(&project);
        assert_eq!(found, found_without(&[]), "{name}");
        assert_eq!(ended.stderr, "", "{name}");
    }
}

#[test]
fn guard_a_link_to_an_ordinary_file_is_read() {
    for (name, ignored) in FILES {
        let project = project();
        let path = project.up.join(name);
        fs::remove_file(&path).unwrap();
        fs::write(project.beside("shared"), format!("{}\n", rule(ignored))).unwrap();
        symlink(project.beside("shared"), &path).unwrap();
        for (found, ended) in [searched(&project), finder(&project)] {
            assert_eq!(found, found_without(&[]), "{name}");
            assert_eq!(ended.stderr, "", "{name}");
        }
    }
}

#[test]
fn guard_a_directory_a_dangling_link_and_a_loop_are_as_no_file() {
    for &behind in Behind::NOTHING {
        for (name, _) in FILES {
            let mut project = project();
            project.put(name, behind);
            let expected = found_without(&[name]);
            assert_eq!(searched(&project).0, expected, "{behind:?} {name}");
            assert_eq!(finder(&project).0, expected, "{behind:?} {name}");
        }
    }
}
