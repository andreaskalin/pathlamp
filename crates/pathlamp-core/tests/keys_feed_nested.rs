//! A `keys.feed` that runs inside another command (a key bound to
//! `keys.feed`, a prompt's line, a command's output) gives the client
//! the same catch-up between its keys as one a script sends: the
//! client's `between_commands` hook runs before its first key and after
//! each key but the last, so that each key is read in the key context
//! the key before it left. Without a hook nothing changes.

use std::cell::Cell;

use pathlamp_core::Session;
use pathlamp_keymap::{Key, parse};
use serde_json::{Value, json};

thread_local! {
    /// How often [`count`] ran on this test's thread.
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

/// A client's `between_commands` that only counts its calls.
fn count(_session: &mut Session) {
    CALLS.with(|calls| calls.set(calls.get() + 1));
}

fn calls() -> usize {
    CALLS.with(Cell::get)
}

fn key(notation: &str) -> Key {
    parse(notation).unwrap()
}

/// A session with `f12` bound to `command` in the document context.
fn bound(command: &str, hooked: bool) -> Session {
    let mut session = Session::new();
    if hooked {
        session.set_between_commands(count);
    }
    session
        .dispatch(
            "keys.bind",
            json!({"context": "document", "keys": "f12", "command": command}),
        )
        .unwrap();
    session
}

/// What the key's commands reported, as `keys.feed` reports it.
fn reported(dispatched: &[pathlamp_core::Ran]) -> Vec<Value> {
    dispatched
        .iter()
        .map(|(command, result)| match result {
            Ok(result) => json!({ "command": command, "result": result }),
            Err(error) => json!({ "command": command, "error": error }),
        })
        .collect()
}

#[test]
fn a_key_bound_to_three_keys_has_the_client_catch_up_before_each_of_them() {
    let mut session = bound("keys.feed keys='j j j'", true);
    CALLS.with(|calls| calls.set(0));

    let fed = session.feed_key(key("f12"));

    assert_eq!(fed.dispatched.len(), 1, "{:?}", fed.dispatched);
    assert_eq!(fed.dispatched[0].0, "keys.feed keys='j j j'");
    assert_eq!(
        calls(),
        3,
        "before the first key, and after each key but the last"
    );
}

#[test]
fn without_a_hook_the_bound_keys_report_what_they_report_with_one() {
    let mut hooked = bound("keys.feed keys='j j j'", true);
    let mut plain = bound("keys.feed keys='j j j'", false);
    CALLS.with(|calls| calls.set(0));

    let without = plain.feed_key(key("f12"));
    assert_eq!(calls(), 0, "no hook, no catch-up");
    let with = hooked.feed_key(key("f12"));

    let inner = |fed: &[pathlamp_core::Ran]| reported(fed)[0]["result"]["dispatched"].clone();
    assert_eq!(inner(&without.dispatched).as_array().unwrap().len(), 3);
    assert_eq!(reported(&with.dispatched), reported(&without.dispatched));
}

/// Regression guard: a key bound to feed itself nests until the
/// dispatch depth limit, 1000 `rpc.recursion_limit`, and the session is
/// whole after it, with the client's hook running at every depth.
#[test]
fn a_key_bound_to_feed_itself_ends_at_the_depth_limit_and_leaves_the_session_whole() {
    let mut session = bound("keys.feed keys=f12", true);

    let fed = session.feed_key(key("f12"));

    let text = serde_json::to_string(&reported(&fed.dispatched)).unwrap();
    assert!(text.contains("rpc.recursion_limit"), "{text}");
    assert!(text.contains("1000"), "{text}");
    assert_eq!(session.dispatch("rpc.ping", json!({})), Ok(json!({})));
    let effective = session
        .dispatch("keys.effective", json!({"context": "document"}))
        .unwrap();
    assert!(
        effective["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["keys"] == "f12" && b["command"] == "keys.feed keys=f12"),
        "the user binding is still there"
    );
    let ping = session.feed_key(key("j"));
    assert_eq!(ping.dispatched.len(), 1, "a key still runs its binding");
}
