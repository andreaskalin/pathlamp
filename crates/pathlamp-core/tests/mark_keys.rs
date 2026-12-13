//! The keys of marks through `keys.feed`: `m <char>` sets a mark and
//! `' <char>` jumps back to it in the vi and emacs profiles, with
//! `` ` <char> `` in vi and the `ctrl-x r` chords in emacs.

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn fixture() -> String {
    let path = format!(
        "{}/../../fixtures/markdown/prompt.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// Sets a mark at line 7 with `set`, moves to line 2, feeds `jump`, and
/// returns the line the jump reached.
fn round_trip(profile: &str, set: &str, jump: &str) -> u64 {
    let mut session = Session::new();
    call(&mut session, "keys.profile", json!({"name": profile}));
    call(&mut session, "doc.open", json!({"path": fixture()}));
    call(
        &mut session,
        "nav.goto",
        json!({"path": fixture(), "line": 7}),
    );
    let fed = call(&mut session, "keys.feed", json!({"keys": set}));
    assert!(fed["dispatched"][0].get("error").is_none(), "{fed}");
    call(
        &mut session,
        "nav.goto",
        json!({"path": fixture(), "line": 2}),
    );
    let fed = call(&mut session, "keys.feed", json!({"keys": jump}));
    let dispatched = &fed["dispatched"];
    assert_eq!(dispatched.as_array().unwrap().len(), 1, "{fed}");
    assert!(dispatched[0].get("error").is_none(), "{fed}");
    dispatched[0]["result"]["pos"]["line"].as_u64().unwrap()
}

#[test]
fn vi_sets_a_mark_with_m_and_jumps_with_quote_and_backtick() {
    assert_eq!(round_trip("vi", "m a", "' a"), 7);
    assert_eq!(round_trip("vi", "m a", "` a"), 7);
}

#[test]
fn emacs_sets_a_mark_with_m_and_jumps_with_quote() {
    assert_eq!(round_trip("emacs", "m a", "' a"), 7);
}

#[test]
fn emacs_has_the_register_chords_as_aliases() {
    assert_eq!(round_trip("emacs", "ctrl-x r space a", "ctrl-x r j a"), 7);
}
