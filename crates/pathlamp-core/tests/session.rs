//! `session.close`, and feeding single keys to a session the way an
//! event loop does: one key at a time, with the pending-sequence
//! timeout fired by the loop rather than simulated.

use pathlamp_core::Session;
use pathlamp_keymap::{DEFAULT_TIMEOUT, Key, parse};
use serde_json::json;

fn key(notation: &str) -> Key {
    parse(notation).unwrap()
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
fn a_new_session_is_open() {
    assert!(!Session::new().is_closed());
}

#[test]
fn session_close_closes_the_session() {
    let mut session = Session::new();
    assert_eq!(session.dispatch("session.close", json!({})), Ok(json!({})));
    assert!(session.is_closed());
}

#[test]
fn keys_feed_q_closes_the_session_through_session_close() {
    let mut session = Session::new();
    let result = session.dispatch("keys.feed", json!({"keys": "q"})).unwrap();
    assert_eq!(result["dispatched"][0]["command"], "session.close");
    assert_eq!(result["dispatched"][0]["result"], json!({}));
    assert!(session.is_closed());
}

#[test]
fn q_is_bound_in_the_base_layer() {
    let mut session = Session::new();
    let result = session
        .dispatch("keys.effective", json!({"context": "document"}))
        .unwrap();
    let q = result["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["keys"] == "q")
        .expect("q is bound");
    assert_eq!(q["command"], "session.close");
    assert_eq!(q["origin"], "base");
}

#[test]
fn feed_key_dispatches_the_bound_command() {
    let mut session = Session::new();
    bind(&mut session, "x", "rpc.ping");
    let fed = session.feed_key(key("x"));
    assert_eq!(fed.dispatched.len(), 1);
    assert_eq!(fed.dispatched[0].0, "rpc.ping");
    assert_eq!(fed.dispatched[0].1, Ok(json!({})));
    assert_eq!(fed.pending_timeout, None);
}

#[test]
fn feed_key_q_closes_the_session() {
    let mut session = Session::new();
    session.feed_key(key("q"));
    assert!(session.is_closed());
}

#[test]
fn feed_key_shares_pending_state_with_keys_feed() {
    let mut session = Session::new();
    bind(&mut session, "x y", "session.close");
    session.feed_key(key("x"));
    session.dispatch("keys.feed", json!({"keys": "y"})).unwrap();
    assert!(session.is_closed());
}

#[test]
fn a_plain_prefix_asks_for_no_timeout() {
    let mut session = Session::new();
    let fed = session.feed_key(key("g"));
    assert!(fed.dispatched.is_empty());
    assert_eq!(fed.pending_timeout, None);
}

#[test]
fn a_binding_that_is_also_a_prefix_asks_for_the_timeout() {
    let mut session = Session::new();
    bind(&mut session, "z", "session.close");
    bind(&mut session, "z z", "rpc.ping");
    let fed = session.feed_key(key("z"));
    assert!(fed.dispatched.is_empty());
    assert_eq!(fed.pending_timeout, Some(DEFAULT_TIMEOUT));
    assert!(!session.is_closed());
}

#[test]
fn key_timeout_resolves_the_pending_binding() {
    let mut session = Session::new();
    bind(&mut session, "z", "session.close");
    bind(&mut session, "z z", "rpc.ping");
    session.feed_key(key("z"));
    let dispatched = session.key_timeout();
    assert_eq!(dispatched.len(), 1);
    assert_eq!(dispatched[0].0, "session.close");
    assert!(session.is_closed());
}

#[test]
fn key_timeout_with_nothing_pending_dispatches_nothing() {
    let mut session = Session::new();
    assert!(session.key_timeout().is_empty());
}
