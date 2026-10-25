//! `text.fuzzy` through `Session::dispatch`.

use codeless_core::Session;
use serde_json::{Value, json};

fn fuzzy(pattern: &str, candidates: Value) -> Value {
    Session::new()
        .dispatch(
            "text.fuzzy",
            json!({"pattern": pattern, "candidates": candidates}),
        )
        .unwrap()
}

#[test]
fn the_best_candidate_comes_first_with_its_score_and_positions() {
    let result = fuzzy(
        "arch",
        json!(["docs/command-api.md", "docs/architecture.md"]),
    );
    let matches = result["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["index"], 1);
    assert_eq!(matches[0]["positions"], json!([5, 6, 7, 8]));
    assert!(matches[0]["score"].as_i64().unwrap() > 0);
}

#[test]
fn matches_are_best_first_and_ties_keep_input_order() {
    let result = fuzzy("ab", json!(["abxxxx", "ab", "ab", "a_b"]));
    let order: Vec<u64> = result["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["index"].as_u64().unwrap())
        .collect();
    assert_eq!(order, vec![1, 2, 0, 3]);
}

#[test]
fn an_empty_pattern_gives_every_candidate_with_score_zero() {
    let result = fuzzy("", json!(["x", "y"]));
    assert_eq!(
        result,
        json!({"matches": [
            {"index": 0, "score": 0, "positions": []},
            {"index": 1, "score": 0, "positions": []},
        ]})
    );
}

#[test]
fn no_candidates_give_no_matches_not_an_error() {
    assert_eq!(fuzzy("arch", json!([])), json!({"matches": []}));
}

#[test]
fn smart_case_applies() {
    assert_eq!(fuzzy("readme", json!(["README"]))["matches"][0]["index"], 0);
    assert_eq!(fuzzy("Readme", json!(["README"])), json!({"matches": []}));
}
