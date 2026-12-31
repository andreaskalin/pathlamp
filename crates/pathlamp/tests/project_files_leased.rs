//! A file that another process holds a lease on, as a file server does:
//! an open that does not wait is refused until the holder has given the
//! lease back. pathlamp waits for that for a while, so that it finds what
//! it finds without the lease, and goes on when the holder keeps it.
//! Linux only. Story project-files-looked-at-first, settled after the
//! review.
#![cfg(target_os = "linux")]

mod common;
#[path = "../../../test-support/lease.rs"]
mod lease;
mod project_files_common;

use std::time::{Duration, Instant};

use lease::Lease;
use project_files_common::{Ended, Project};
use serde_json::{Value, json};

/// The time an answer may take when the lease is kept: some seconds, and
/// far less than the 45 after which the system takes it back.
const KEPT: Duration = Duration::from_secs(15);

/// `a.rs` and `b.rs`, which `.gitignore` leaves out, a file with no
/// extension, and an `.editorconfig` beside the project and in it.
fn project() -> Project {
    let project = Project::new();
    project.write("project/a.rs", "\tfn main() {}\n");
    project.write("project/b.rs", "\tfn main() {}\n");
    project.write("project/plain", "text\n");
    project.write("project/.gitignore", "b.rs\nplain\n");
    project.write(".editorconfig", "[*]\ntab_width = 3\n");
    project.write("project/.editorconfig", "[*]\ntab_width = 7\n");
    project
}

const SEARCH: [&str; 4] = ["run", "--wait", "search.tree", "pattern=main"];
const FINDER: [&str; 4] = ["run", "--wait", "search.files", "pattern="];
const INDEX: [&str; 3] = ["run", "--wait", "sym.index"];
const LIST: [&str; 5] = ["run", "--wait", "fs.list", "path=.", "ignore=true"];
const CLASSIFY: [&str; 3] = ["run", "fs.classify", "path=plain"];
const RENDER: [&str; 2] = ["render", "a.rs"];

fn run_with_lease(args: &[&str], file: &str, obliging: bool) -> Ended {
    let project = project();
    let lease = Lease::on(&project.root.join(file), obliging);
    let ended = project.pathlamp_within(KEPT, args, "", None);
    lease.assert_was_asked_back();
    ended
}

/// `args` print the same whether `file` is leased or not, when the
/// holder gives the lease back.
#[track_caller]
fn as_without_the_lease(args: &[&str], file: &str) {
    let plain = project().pathlamp(args, "");
    assert_eq!(plain.code, Some(0), "{}", plain.stderr);
    let leased = run_with_lease(args, file, true);
    assert_eq!(leased.code, Some(0), "{args:?}: {}", leased.stderr);
    // What differs from run to run: the root, and the times.
    let same = |ended: &Ended| match serde_json::from_str::<Value>(&ended.stdout) {
        Ok(Value::Object(mut answer)) => {
            answer.remove("root");
            if let Some(Value::Array(entries)) = answer.get_mut("entries") {
                for entry in entries {
                    entry.as_object_mut().unwrap().remove("mtime");
                }
            }
            json!(answer).to_string()
        }
        _ => ended.stdout.clone(),
    };
    assert_eq!(same(&leased), same(&plain), "{args:?} with {file} leased");
    assert_eq!(leased.stderr, "", "{args:?}");
}

#[test]
fn the_rules_of_a_leased_ignore_file_hold() {
    for args in [&SEARCH[..], &FINDER, &INDEX, &LIST] {
        as_without_the_lease(args, ".gitignore");
    }
}

#[test]
fn a_leased_editorconfig_holds() {
    as_without_the_lease(&RENDER, ".editorconfig");
}

#[test]
fn a_leased_file_is_classified() {
    as_without_the_lease(&CLASSIFY, "plain");
}

/// The files that a walk finds are opened the same way.
#[test]
fn a_leased_file_is_searched_and_indexed() {
    for args in [&SEARCH[..], &INDEX] {
        as_without_the_lease(args, "a.rs");
    }
}

// A holder that keeps it.

#[test]
fn guard_the_commands_answer_when_the_lease_of_a_settings_file_is_kept() {
    for args in [&SEARCH[..], &FINDER, &INDEX, &LIST] {
        let ended = run_with_lease(args, ".gitignore", false);
        assert!(ended.result().is_object(), "{args:?}");
    }
    let ended = run_with_lease(&RENDER, ".editorconfig", false);
    assert_eq!(ended.code, Some(0), "{}", ended.stderr);
    // The width that the next file up gives.
    assert_eq!(ended.stdout, "   fn main() {}\n");
}

#[test]
fn guard_a_file_whose_lease_is_kept_is_an_error_to_classify() {
    let ended = run_with_lease(&CLASSIFY, "plain", false);
    assert_eq!(ended.code, Some(1), "{}", ended.stdout);
    assert!(ended.stderr.contains("fs.unreadable"), "{}", ended.stderr);
}

/// However many of them there are, they are waited for together.
#[test]
fn the_editorconfig_files_above_a_file_are_waited_for_together() {
    let project = project();
    let mut dir = String::from("project/");
    let mut leases = Vec::new();
    for _ in 0..5 {
        dir.push_str("d/");
        let settings = format!("{dir}.editorconfig");
        project.write(&settings, "[*]\ntab_width = 2\n");
        let settings = project.root.parent().unwrap().join(settings);
        leases.push(Lease::on(&settings, false));
    }
    let file = format!("{}a.rs", dir.strip_prefix("project/").unwrap());
    project.write(&format!("{dir}a.rs"), "\tx\n");
    let began = Instant::now();
    let ended = project.pathlamp_within(KEPT, &["render", &file], "", None);
    let took = began.elapsed();
    for lease in &leases {
        lease.assert_was_asked_back();
    }
    assert_eq!(ended.stdout, "       x\n", "{}", ended.stderr);
    // Two seconds for all of them, and not for each.
    assert!(took < Duration::from_secs(6), "{took:?}");
}

/// The file counts as not there, so its rules do not hold: that is said,
/// with the reason. Story tags-and-ignores-in-bounds.
#[test]
fn an_ignore_file_whose_lease_is_kept_is_named_with_the_reason() {
    for args in [&SEARCH[..], &FINDER, &INDEX, &LIST] {
        let ended = run_with_lease(args, ".gitignore", false);
        let named: Vec<&str> = ended
            .stderr
            .lines()
            .filter(|line| line.contains("/.gitignore is left out"))
            .collect();
        assert_eq!(named.len(), 1, "{args:?}: {}", ended.stderr);
        assert!(named[0].contains("lease"), "{args:?}: {}", named[0]);
    }
}

/// The settings of the next file up hold in its place.
#[test]
fn an_editorconfig_whose_lease_is_kept_is_named_with_the_reason() {
    let ended = run_with_lease(&RENDER, ".editorconfig", false);
    assert_eq!(ended.stdout, "   fn main() {}\n");
    let named: Vec<&str> = ended
        .stderr
        .lines()
        .filter(|line| line.contains("/project/.editorconfig is left out"))
        .collect();
    assert_eq!(named.len(), 1, "{}", ended.stderr);
    assert!(named[0].contains("lease"), "{}", named[0]);
}
