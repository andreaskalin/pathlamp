//! The other files that pathlamp reads by a name nobody typed: a `tags`
//! file and the reader's own configuration. Story
//! project-files-looked-at-first.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs;
use std::os::unix::fs::symlink;

use project_files_common::{Behind, Project};
use serde_json::{Value, json};

// `tags`.

/// A project whose `a.rs` has `main`, and a `tags` file that says so.
fn tagged() -> Project {
    let project = Project::new();
    project.write("project/a.rs", "fn main() {}\n");
    project.write("project/tags", "main\ta.rs\t1;\"\tf\n");
    project
}

fn definition() -> (&'static str, Value) {
    ("sym.definition", json!({"name": "main"}))
}

#[track_caller]
fn tags_left_out(behind: Behind) {
    let mut project = tagged();
    let path = project.put("project/tags", behind);
    let (answers, ended) = project.batch(&[definition(), definition()]);
    for answer in &answers {
        assert_ne!(answer["result"]["source"], "tags", "{answer}");
    }
    project.assert_no_pipe_was_opened();
    ended.assert_names_once(&path);
}

#[cfg(target_os = "linux")]
#[test]
fn a_tags_file_that_is_a_link_to_dev_zero_is_left_out_with_a_message() {
    tags_left_out(Behind::Zero);
}

#[test]
fn a_tags_file_that_is_a_link_to_the_terminal_is_left_out_with_a_message() {
    tags_left_out(Behind::Terminal);
}

#[test]
fn a_tags_file_that_is_a_pipe_is_left_out_with_a_message() {
    tags_left_out(Behind::Pipe);
    tags_left_out(Behind::LinkToPipe);
}

#[test]
fn guard_an_ordinary_tags_file_answers_and_nothing_is_said() {
    let project = tagged();
    let (answers, ended) = project.batch(&[definition()]);
    assert_eq!(answers[0]["result"]["source"], "tags", "{}", answers[0]);
    assert_eq!(ended.stderr, "");
}

/// A tags file may be large: only that it does not hold the session.
#[test]
fn guard_a_tags_file_of_100_mb_a_directory_and_a_broken_link_do_not_hold_it() {
    for &behind in [Behind::Huge].iter().chain(Behind::NOTHING) {
        let mut project = tagged();
        project.put("project/tags", behind);
        let file = project.root.join("a.rs");
        let (answers, _) = project.batch(&[definition(), ("doc.open", json!({"path": file}))]);
        assert!(answers[1]["error"].is_null(), "{behind:?}: {}", answers[1]);
    }
}

// The reader's own configuration: an error, not a hang.

/// `pathlamp run config.sources` with `behind` at `file` in the reader's
/// configuration directory.
#[track_caller]
fn configuration_is_an_error(file: &str, behind: Behind) {
    let mut project = Project::new();
    let path = project.put(&format!("home/.config/pathlamp/{file}"), behind);
    let home = project.up.join("home");
    let ended = project.pathlamp_at_home(&["run", "config.sources"], "", Some(&home));
    assert!(ended.result()["sources"].is_array(), "{}", ended.stdout);
    project.assert_no_pipe_was_opened();
    ended.assert_names_once(&path);
    assert!(!ended.stderr.contains("out of memory"), "{}", ended.stderr);
}

const CONFIGURATION: [&str; 3] = ["config.toml", "editors.toml", "rules/rust.toml"];

#[cfg(target_os = "linux")]
#[test]
fn configuration_that_is_a_link_to_dev_zero_is_an_error() {
    for file in CONFIGURATION {
        configuration_is_an_error(file, Behind::Zero);
    }
}

#[test]
fn configuration_that_is_a_pipe_is_an_error() {
    for file in CONFIGURATION {
        configuration_is_an_error(file, Behind::Pipe);
    }
}

#[test]
fn guard_configuration_that_is_a_directory_is_an_error() {
    for file in CONFIGURATION {
        configuration_is_an_error(file, Behind::Directory);
    }
}

#[test]
fn guard_configuration_through_a_link_to_an_ordinary_file_holds() {
    let project = Project::new();
    project.write("dotfiles/config.toml", "view.wrap = false\n");
    let config = project.up.join("home/.config/pathlamp");
    fs::create_dir_all(&config).unwrap();
    symlink(
        project.up.join("dotfiles/config.toml"),
        config.join("config.toml"),
    )
    .unwrap();
    let home = project.up.join("home");
    let ended = project.pathlamp_at_home(&["run", "config.get", "name=view.wrap"], "", Some(&home));
    assert_eq!(ended.result(), false);
    assert_eq!(ended.stderr, "");
}
