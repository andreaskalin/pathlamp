//! The keys of go to definition through `keys.feed`, the lint and the
//! help sheet.

use pathlamp_core::Session;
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
fn feeding_g_d_in_vi_dispatches_sym_definition() {
    assert_eq!(dispatched("vi", "g d"), ["sym.definition"]);
}

#[test]
fn feeding_d_and_alt_dot_in_emacs_dispatches_sym_definition() {
    assert_eq!(dispatched("emacs", "D"), ["sym.definition"]);
    assert_eq!(dispatched("emacs", "alt-."), ["sym.definition"]);
}

#[test]
fn feeding_t_in_less_dispatches_sym_definition() {
    assert_eq!(dispatched("less", "t"), ["sym.definition"]);
}

#[test]
fn the_help_sheet_lists_go_to_definition() {
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let text = call(&mut session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.contains("go to definition"), "{text}");
}
