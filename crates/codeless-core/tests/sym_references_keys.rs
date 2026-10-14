//! The keys of find references through `keys.feed`, the lint and the
//! help sheet.

use codeless_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The commands `keys.feed` dispatched for `keys` under `profile`.
fn dispatched(profile: &str, keys: &str) -> Vec<String> {
    let mut session = Session::new();
    call(&mut session, "keys.profile", json!({"name": profile}));
    let result = call(&mut session, "keys.feed", json!({"keys": keys}));
    result["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn feeding_g_r_in_vi_dispatches_sym_references() {
    assert_eq!(dispatched("vi", "g r"), ["sym.references"]);
}

#[test]
fn feeding_r_and_alt_comma_in_emacs_dispatches_sym_references() {
    assert_eq!(dispatched("emacs", "R"), ["sym.references"]);
    assert_eq!(dispatched("emacs", "alt-,"), ["sym.references"]);
}

#[test]
fn feeding_t_in_less_dispatches_sym_references() {
    assert_eq!(dispatched("less", "T"), ["sym.references"]);
}

#[test]
fn keys_lint_passes_with_the_new_keys() {
    let mut session = Session::new();
    let result = session.dispatch("keys.lint", json!({})).unwrap();
    assert_eq!(result["errors"], json!([]), "{result}");
}

#[test]
fn the_help_sheet_lists_references() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let text = call(&mut session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.contains("references"), "{text}");
}
