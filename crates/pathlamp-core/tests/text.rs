//! `text.search` through `Session::dispatch`.

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

fn prose() -> String {
    format!(
        "{}/../../fixtures/text/prose.txt",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn search(extra: Value) -> Result<Value, pathlamp_command::Error> {
    let mut params = json!({"path": prose()});
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    Session::new().dispatch("text.search", params)
}

fn starts(result: &Value) -> Vec<(u64, u64)> {
    result["ranges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["start"]["line"].as_u64().unwrap(),
                r["start"]["col"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn matches_are_ranges_with_offset_line_and_col_at_both_ends() {
    let result = search(json!({"pattern": "markless"})).unwrap();
    assert_eq!(
        result,
        json!({"ranges": [{
            "start": {"offset": 4, "line": 1, "col": 5},
            "end": {"offset": 12, "line": 1, "col": 13},
        }]})
    );
}

#[test]
fn smart_case_with_an_upper_case_letter_is_sensitive() {
    let result = search(json!({"pattern": "Doc", "case": "smart"})).unwrap();
    assert_eq!(starts(&result), [(2, 1)]);
}

#[test]
fn smart_case_without_an_upper_case_letter_is_insensitive() {
    let result = search(json!({"pattern": "doc", "case": "smart", "word": true})).unwrap();
    assert_eq!(starts(&result), [(2, 1), (2, 6), (2, 14), (3, 48)]);
}

#[test]
fn smart_case_is_the_default() {
    let default = search(json!({"pattern": "doc"})).unwrap();
    let smart = search(json!({"pattern": "doc", "case": "smart"})).unwrap();
    assert_eq!(default, smart);
}

#[test]
fn word_does_not_match_inside_docs() {
    let plain = search(json!({"pattern": "doc", "case": "sensitive"})).unwrap();
    let word = search(json!({"pattern": "doc", "case": "sensitive", "word": true})).unwrap();
    assert_eq!(starts(&plain), [(1, 29), (2, 6), (3, 5), (3, 28), (3, 48)]);
    assert_eq!(starts(&word), [(2, 6), (3, 48)]);
}

#[test]
fn plain_mode_is_literal_and_regex_mode_is_not() {
    let plain = search(json!({"pattern": "a.b", "mode": "plain"})).unwrap();
    assert_eq!(plain["ranges"].as_array().unwrap().len(), 1);
    let plain_paren = search(json!({"pattern": "(c)"})).unwrap();
    assert_eq!(plain_paren["ranges"].as_array().unwrap().len(), 1);
    let regex = search(json!({"pattern": "^Plain.*literally", "mode": "regex"})).unwrap();
    assert_eq!(starts(&regex), [(4, 1)]);
}

#[test]
fn an_invalid_regex_is_error_32602_with_a_byte_offset() {
    let error = search(json!({"pattern": "(", "mode": "regex"})).unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "search.invalid_pattern");
    assert_eq!(error.data("offset"), Some(&json!(0)));
}

#[test]
fn a_missing_file_is_not_found() {
    let error = Session::new()
        .dispatch(
            "text.search",
            json!({"path": "/no/such/file", "pattern": "x"}),
        )
        .unwrap_err();
    assert_eq!(error.kind(), "doc.not_found");
}
