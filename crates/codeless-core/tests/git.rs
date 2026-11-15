//! The `git` command module is registered, and no `git.*` command is
//! in the discovery document yet.

use codeless_core::Session;
use serde_json::json;

#[test]
fn register_all_succeeds_with_the_git_module() {
    // `Session::new` runs `register_all`, which panics on a bad
    // registration; building one is the check.
    let _session = Session::new();
}

#[test]
fn discovery_lists_no_git_command_yet() {
    let document = Session::new().dispatch("rpc.discover", json!({})).unwrap();
    let names: Vec<&str> = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert!(
        names.iter().all(|name| !name.starts_with("git.")),
        "unexpected git command in {names:?}"
    );
}
