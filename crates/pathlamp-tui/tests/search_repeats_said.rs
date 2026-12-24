//! The descriptions of `search.next`, `search.prev` and `prompt.accept`
//! say what `n`, `N` and an empty search line do (P108).

use pathlamp_core::Session;
use serde_json::json;

fn description(name: &str) -> String {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    let discovered = session.dispatch("rpc.discover", json!({})).unwrap();
    let methods = discovered["methods"].as_array().unwrap();
    let method = methods.iter().find(|m| m["name"] == name).unwrap();
    method["description"].as_str().unwrap().to_owned()
}

#[test]
fn the_descriptions_of_next_and_prev_speak_of_the_direction_of_the_search() {
    for name in ["search.next", "search.prev"] {
        let said = description(name);
        assert!(said.contains("direction"), "{name}: {said}");
    }
}

#[test]
fn the_description_of_prompt_accept_says_that_an_empty_search_line_repeats() {
    let said = description("prompt.accept");
    assert!(said.contains("repeat"), "{said}");
}
