//! `keys.feed`, through `Session::dispatch`. The shipped `vi`
//! profile binds `g g` and `j` but not bare `g`; the `view.*` commands
//! it binds to do not exist yet, so their dispatch reports `-32601`.

use codeless_command::code;
use codeless_core::Session;
use serde_json::{Value, json};

fn feed(session: &mut Session, params: Value) -> Vec<Value> {
    let result = session.dispatch("keys.feed", params).unwrap();
    result["dispatched"].as_array().unwrap().clone()
}

fn commands(dispatched: &[Value]) -> Vec<&str> {
    dispatched
        .iter()
        .map(|d| d["command"].as_str().unwrap())
        .collect()
}

fn bind(session: &mut Session, keys: &str, command: &str) {
    session
        .dispatch(
            "keys.bind",
            json!({"context": "document", "keys": keys, "command": command}),
        )
        .unwrap();
}

#[test]
fn g_g_dispatches_its_bound_command() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "g g"}));
    assert_eq!(commands(&dispatched), ["view.goto target=line value=1"]);
    assert_eq!(dispatched[0]["error"]["code"], code::UNKNOWN_METHOD);
    assert_eq!(dispatched[0]["error"]["data"]["kind"], "rpc.unknown_method");
}

#[test]
fn a_bare_prefix_dispatches_nothing() {
    let mut session = Session::new();
    assert!(feed(&mut session, json!({"keys": "g"})).is_empty());
}

#[test]
fn a_pending_prefix_is_continued_by_the_next_feed() {
    let mut session = Session::new();
    feed(&mut session, json!({"keys": "g"}));
    let dispatched = feed(&mut session, json!({"keys": "g"}));
    assert_eq!(commands(&dispatched), ["view.goto target=line value=1"]);
}

#[test]
fn wait_lets_a_bare_prefix_time_out_with_nothing_dispatched() {
    let mut session = Session::new();
    assert!(feed(&mut session, json!({"keys": "g", "wait": true})).is_empty());
    // The timeout cleared the pending `g`: another `g` starts afresh.
    assert!(feed(&mut session, json!({"keys": "g"})).is_empty());
}

#[test]
fn wait_resolves_a_binding_that_is_also_a_prefix() {
    let mut session = Session::new();
    bind(&mut session, "g", "view.goto target=top");
    assert!(feed(&mut session, json!({"keys": "g"})).is_empty());
    let mut session = Session::new();
    bind(&mut session, "g", "view.goto target=top");
    let dispatched = feed(&mut session, json!({"keys": "g", "wait": true}));
    assert_eq!(commands(&dispatched), ["view.goto target=top"]);
}

#[test]
fn a_count_is_passed_as_the_count_parameter() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "5 j"}));
    assert_eq!(commands(&dispatched), ["view.scroll count=5 unit=line"]);
}

#[test]
fn a_count_multiplies_a_bound_count() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "5 k"}));
    assert_eq!(commands(&dispatched), ["view.scroll count=-5 unit=line"]);
}

#[test]
fn an_unbound_key_dispatches_nothing_and_succeeds() {
    let mut session = Session::new();
    assert!(feed(&mut session, json!({"keys": "z"})).is_empty());
}

#[test]
fn a_successful_dispatch_reports_its_result() {
    let mut session = Session::new();
    bind(&mut session, "z", "keys.profile name=less");
    let dispatched = feed(&mut session, json!({"keys": "z"}));
    assert_eq!(
        dispatched,
        [json!({"command": "keys.profile name=less", "result": {}})]
    );
    // Keys after it resolve against the new profile: `less` binds bare `g`.
    let dispatched = feed(&mut session, json!({"keys": "g", "wait": true}));
    assert_eq!(commands(&dispatched), ["view.goto target=line value=1"]);
}

#[test]
fn every_resolution_of_a_sequence_is_dispatched_in_order() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "j g g k"}));
    assert_eq!(
        commands(&dispatched),
        [
            "view.scroll unit=line",
            "view.goto target=line value=1",
            "view.scroll count=-1 unit=line",
        ]
    );
}

#[test]
fn a_bound_command_that_does_not_parse_is_reported_in_its_entry() {
    let mut session = Session::new();
    bind(&mut session, "z", "not a command");
    let dispatched = feed(&mut session, json!({"keys": "z"}));
    assert_eq!(commands(&dispatched), ["not a command"]);
    assert_eq!(dispatched[0]["error"]["code"], code::INVALID_PARAMS);
    assert_eq!(
        dispatched[0]["error"]["data"]["kind"],
        "keys.invalid_command"
    );
}

#[test]
fn malformed_notation_is_minus_32602() {
    let mut session = Session::new();
    let error = session
        .dispatch("keys.feed", json!({"keys": "ctrl-"}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "keys.invalid_notation");
}

#[test]
fn pending_keys_show_the_count_and_keys_typed_so_far() {
    let mut session = Session::new();
    assert_eq!(session.pending_keys(), "");
    feed(&mut session, json!({"keys": "2"}));
    assert_eq!(session.pending_keys(), "2");
    feed(&mut session, json!({"keys": "g"}));
    assert_eq!(session.pending_keys(), "2g");
    feed(&mut session, json!({"keys": "g"}));
    assert_eq!(session.pending_keys(), "");
}

#[test]
fn char_binding_takes_the_typed_key_as_a_parameter() {
    let mut session = Session::new();
    bind(&mut session, "m <char>", "mark.set name={char}");
    let dispatched = feed(&mut session, json!({"keys": "m a"}));
    // `mark.set` does not exist yet; the command string shows the filled
    // in key, as a string.
    assert_eq!(commands(&dispatched), ["mark.set name=a"]);
    assert_eq!(dispatched[0]["error"]["code"], code::UNKNOWN_METHOD);
    // A digit stays a string.
    let dispatched = feed(&mut session, json!({"keys": "m 1"}));
    assert_eq!(commands(&dispatched), [r#"mark.set name='"1"'"#]);
}

#[test]
fn a_specific_binding_wins_over_char() {
    let mut session = Session::new();
    bind(&mut session, "m <char>", "mark.set name={char}");
    bind(&mut session, "m x", "mark.special");
    let dispatched = feed(&mut session, json!({"keys": "m x m y"}));
    assert_eq!(commands(&dispatched), ["mark.special", "mark.set name=y"]);
}

#[test]
fn effective_shows_char_as_written() {
    let mut session = Session::new();
    bind(&mut session, "m <char>", "mark.set name={char}");
    let result = session
        .dispatch("keys.effective", json!({"context": "document"}))
        .unwrap();
    assert!(result["bindings"].as_array().unwrap().iter().any(|b| {
        b["keys"] == "m <char>" && b["command"] == "mark.set name={char}" && b["origin"] == "user"
    }));
}
