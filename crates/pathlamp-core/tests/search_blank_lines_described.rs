//! The descriptions of the search commands say what is found on an empty
//! line, and no longer that a match has a character (release 2,
//! search-finds-empty-lines).

use pathlamp_core::Session;
use serde_json::{Value, json};

fn methods() -> Vec<Value> {
    let mut session = Session::new();
    let discovered = session.dispatch("rpc.discover", json!({})).unwrap();
    discovered["methods"].as_array().unwrap().clone()
}

#[test]
fn the_commands_that_give_matches_say_that_empty_lines_are_found() {
    let methods = methods();
    for name in ["text.search", "search.filter_lines", "search.tree"] {
        let method = methods.iter().find(|m| m["name"] == name).unwrap();
        let said = method.to_string().to_lowercase();
        assert!(said.contains("empty line"), "{name}");
    }
}

#[test]
fn no_description_says_that_only_matches_of_some_characters_are_given() {
    for method in methods() {
        let said = method.to_string().to_lowercase();
        let name = &method["name"];
        assert!(!said.contains("non-empty match"), "{name}");
    }
}
