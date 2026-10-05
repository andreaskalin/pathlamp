//! `config.get`, `config.set`, `config.toggle` and `config.list` through
//! the dispatcher.

use codeless_command::code;
use codeless_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn code_of(session: &mut Session, method: &str, params: Value) -> i32 {
    session.dispatch(method, params).unwrap_err().code()
}

#[test]
fn list_reports_every_option_at_its_default_with_a_description() {
    let mut session = Session::new();
    let list = call(&mut session, "config.list", json!({}));
    let options = list["options"].as_array().unwrap();
    assert!(!options.is_empty());
    for o in options {
        assert!(!o["description"].as_str().unwrap().is_empty(), "{o}");
        assert_eq!(o["value"], o["default"], "{o}");
        assert!(o["schema"].is_object(), "{o}");
    }
}

#[test]
fn get_returns_the_default_before_any_set() {
    let mut session = Session::new();
    let got = call(
        &mut session,
        "config.get",
        json!({"name": "tui.breadcrumbs"}),
    );
    assert_eq!(got, json!(true));
}

#[test]
fn set_then_get_returns_the_new_value() {
    let mut session = Session::new();
    call(
        &mut session,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
    assert_eq!(
        call(&mut session, "config.get", json!({"name": "view.wrap"})),
        json!(false)
    );
    let list = call(&mut session, "config.list", json!({}));
    let wrap = list["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "view.wrap")
        .unwrap();
    assert_eq!(
        (&wrap["value"], &wrap["default"]),
        (&json!(false), &json!(true))
    );
}

#[test]
fn set_with_a_schema_invalid_value_is_rejected_and_changes_nothing() {
    let mut session = Session::new();
    let params = json!({"name": "view.wrap", "value": "yes"});
    assert_eq!(
        code_of(&mut session, "config.set", params),
        code::INVALID_PARAMS
    );
    assert_eq!(
        call(&mut session, "config.get", json!({"name": "view.wrap"})),
        json!(true)
    );
}

#[test]
fn an_unknown_option_is_1001_for_get_set_and_toggle() {
    let mut session = Session::new();
    let name = json!({"name": "no.such"});
    assert_eq!(
        code_of(&mut session, "config.get", name.clone()),
        code::NOT_FOUND
    );
    assert_eq!(
        code_of(&mut session, "config.toggle", name),
        code::NOT_FOUND
    );
    let set = json!({"name": "no.such", "value": 1});
    assert_eq!(code_of(&mut session, "config.set", set), code::NOT_FOUND);
}

#[test]
fn toggle_flips_a_boolean_and_a_second_call_flips_it_back() {
    let mut session = Session::new();
    let name = json!({"name": "tui.breadcrumbs"});
    assert_eq!(
        call(&mut session, "config.toggle", name.clone()),
        json!(false)
    );
    assert_eq!(call(&mut session, "config.get", name.clone()), json!(false));
    assert_eq!(call(&mut session, "config.toggle", name), json!(true));
}

#[test]
fn toggle_of_a_non_boolean_option_is_invalid_params() {
    let mut session = Session::new();
    let name = json!({"name": "config.dir"});
    assert_eq!(
        code_of(&mut session, "config.toggle", name),
        code::INVALID_PARAMS
    );
}
