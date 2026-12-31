//! What holds for all the git calls that this crate builds: one that
//! looks at the work tree looks into no submodule. Git would start
//! itself there, by the submodule's own configuration, which can name a
//! program.

use std::fs;
use std::path::Path;

use pathlamp_git::blame::blame_call;
use pathlamp_git::call::{
    GitCall, diff_call, prefix_call, repository_call, settings_call, show_call, status_call,
};

/// Every function that builds a call, with the calls it can build.
fn calls() -> Vec<(&'static str, Vec<GitCall>)> {
    let blame = |ignore| blame_call(Path::new("/w/a"), Path::new("/w"), ignore);
    vec![
        ("blame_call", vec![blame(false), blame(true)]),
        (
            "diff_call",
            vec![diff_call("a", None), diff_call("a", Some("b"))],
        ),
        ("prefix_call", vec![prefix_call()]),
        ("repository_call", vec![repository_call()]),
        ("settings_call", vec![settings_call()]),
        ("show_call", vec![show_call("HEAD")]),
        ("status_call", vec![status_call()]),
    ]
}

#[test]
fn every_diff_and_status_call_leaves_the_inside_of_submodules_alone() {
    let mut looked_at = 0;
    for (name, calls) in calls() {
        for GitCall { args } in calls {
            if !["diff", "status"].contains(&args[0].as_str()) {
                continue;
            }
            looked_at += 1;
            let options = args.iter().take_while(|arg| *arg != "--");
            let last = options
                .filter(|arg| arg.starts_with("--ignore-submodules"))
                .last();
            assert_eq!(
                last.map(String::as_str),
                Some("--ignore-submodules=dirty"),
                "{name}: {args:?}"
            );
        }
    }
    assert_eq!(looked_at, 3);
}

/// A new function has to join [`calls`].
#[test]
fn the_calls_looked_at_are_all_that_the_crate_builds() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for entry in fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        assert!(path.is_file(), "a directory, not looked into: {path:?}");
        let text = fs::read_to_string(&path).unwrap();
        // The parts that begin with the name of a function.
        for function in text.split("fn ").skip(1) {
            let head = function.split('{').next().unwrap();
            if head.contains("-> GitCall") {
                found.push(head.split('(').next().unwrap().to_owned());
            }
        }
    }
    found.sort();
    let known: Vec<&str> = calls().iter().map(|(name, _)| *name).collect();
    assert_eq!(found, known);
}
