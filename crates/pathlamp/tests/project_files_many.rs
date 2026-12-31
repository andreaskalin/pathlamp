//! Many settings files left out in one session: ten are named on
//! standard error, and one line says how many more there are. Story
//! project-files-looked-at-first, settled after the review.
#![cfg(unix)]

mod common;
mod project_files_common;

use project_files_common::{Behind, Ended, Project};
use serde_json::json;

/// The most files that a session names.
const NAMED: usize = 10;

/// A project of `count` directories, each with an ignore file that is
/// left out.
fn project(count: usize) -> Project {
    let mut project = Project::new();
    for n in 0..count {
        project.write(&format!("project/d{n:02}/a.rs"), "fn main() {}\n");
        // It is not opened, so it needs no writer.
        project.put(&format!("project/d{n:02}/.gitignore"), Behind::Terminal);
    }
    project
}

/// The lines of standard error that name a file, and the others.
fn lines(ended: &Ended) -> (Vec<&str>, Vec<&str>) {
    ended
        .stderr
        .lines()
        .partition(|line| line.contains(".gitignore"))
}

/// Ten files by name, each another, and one line that says `more`.
#[track_caller]
fn assert_ten_and(ended: &Ended, more: usize) {
    let (mut named, others) = lines(ended);
    named.sort_unstable();
    named.dedup();
    assert_eq!(named.len(), NAMED, "{}", ended.stderr);
    assert_eq!(others.len(), 1, "{}", ended.stderr);
    let says = format!("{more} more");
    assert!(others[0].contains(&says), "no `{says}`: {}", ended.stderr);
    assert_eq!(ended.stderr.lines().count(), NAMED + 1, "{}", ended.stderr);
}

#[test]
fn a_walk_names_ten_files_and_says_how_many_more() {
    for (count, more) in [(11, 1), (13, 3), (40, 30)] {
        for args in [
            ["run", "--wait", "search.tree", "pattern=main"],
            ["run", "--wait", "search.files", "pattern="],
        ] {
            let ended = project(count).pathlamp(&args, "");
            assert!(ended.result().is_object());
            assert_ten_and(&ended, more);
        }
    }
}

/// The ten are the session's, not each command's.
#[test]
fn a_session_names_ten_files_whatever_the_number_of_commands() {
    let project = project(13);
    let requests: Vec<_> = (0..13)
        .map(|n| {
            let dir = project.root.join(format!("d{n:02}"));
            ("fs.list", json!({"path": dir, "ignore": true}))
        })
        .collect();
    let (_, ended) = project.batch_with_jobs(&requests);
    let (named, others) = lines(&ended);
    assert_eq!(named.len(), NAMED, "{}", ended.stderr);
    assert!(!others.is_empty(), "no line says how many more");
}

#[test]
fn guard_ten_files_are_all_named_and_nothing_more_is_said() {
    let project = project(NAMED);
    let ended = project.pathlamp(&["run", "--wait", "search.files", "pattern="], "");
    for n in 0..NAMED {
        ended.assert_names_once(&project.root.join(format!("d{n:02}/.gitignore")));
    }
    assert_eq!(ended.stderr.lines().count(), NAMED, "{}", ended.stderr);
}
