//! The `git` command module is registered, and `git.blame`, `git.diff`,
//! `git.show` and `git.status` are its commands in the discovery
//! document so far.

use pathlamp_core::Session;
use serde_json::json;

#[test]
fn register_all_succeeds_with_the_git_module() {
    // `Session::new` runs `register_all`, which panics on a bad
    // registration; building one is the check.
    let _session = Session::new();
}

#[test]
fn discovery_lists_git_blame_git_diff_git_show_and_git_status_and_no_other_git_command() {
    let document = Session::new().dispatch("rpc.discover", json!({})).unwrap();
    let names: Vec<&str> = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .filter(|name| name.starts_with("git."))
        .collect();
    assert_eq!(names, ["git.blame", "git.diff", "git.show", "git.status"]);
}
