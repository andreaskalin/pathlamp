//! Reloading the user key bindings with `config.reload`, through the
//! dispatcher.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

fn session(name: &str, config: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-reload-{name}-"))
        .tempdir()
        .unwrap();
    let dir = temp.path().to_owned();
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("config.toml");
    fs::write(&file, config).unwrap();
    let session = Session::with_config(
        &[],
        load(ConfigSpec {
            file: Some(file.clone()),
            ..ConfigSpec::default()
        }),
    );
    (temp, session, file)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn binding(session: &mut Session, keys: &str) -> Option<Value> {
    let effective = call(session, "keys.effective", json!({"context": "document"}));
    effective["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["keys"] == keys)
        .cloned()
}

fn command_fed(session: &mut Session, keys: &str) -> Value {
    call(session, "keys.feed", json!({"keys": keys}))["dispatched"][0]["command"].clone()
}

#[test]
fn a_binding_added_to_the_file_dispatches_after_reload() {
    let (_dir, mut session, file) = session("add", "");
    assert_eq!(command_fed(&mut session, "ctrl-j"), Value::Null);
    fs::write(&file, "[keys.document]\n\"ctrl-j\" = \"config.list\"\n").unwrap();
    let result = call(&mut session, "config.reload", json!({}));
    assert_eq!(result["failures"], json!([]));
    assert_eq!(command_fed(&mut session, "ctrl-j"), "config.list");
}

#[test]
fn a_binding_removed_from_the_file_is_gone_after_reload() {
    let (_dir, mut session, file) =
        session("remove", "[keys.document]\n\"ctrl-j\" = \"config.list\"\n");
    assert!(binding(&mut session, "ctrl-j").is_some());
    fs::write(&file, "").unwrap();
    call(&mut session, "config.reload", json!({}));
    assert!(binding(&mut session, "ctrl-j").is_none());
}

#[test]
fn a_bad_entry_is_a_failure_of_the_reload_and_the_valid_ones_apply() {
    let (_dir, mut session, file) = session("bad", "");
    fs::write(
        &file,
        "[keys.document]\n\"ctrl-k\" = \"nope.nothing\"\n\"ctrl-j\" = \"config.list\"\n",
    )
    .unwrap();
    let result = call(&mut session, "config.reload", json!({}));
    let failures = result["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0]["line"], 2);
    assert!(
        failures[0]["message"]
            .as_str()
            .unwrap()
            .contains("nope.nothing")
    );
    assert!(binding(&mut session, "ctrl-k").is_none());
    assert_eq!(command_fed(&mut session, "ctrl-j"), "config.list");
}

#[test]
fn failures_do_not_pile_up_over_repeated_reloads() {
    let (_dir, mut session, file) = session("pile", "");
    fs::write(&file, "[keys.document]\n\"ctrl-k\" = \"nope.nothing\"\n").unwrap();
    call(&mut session, "config.reload", json!({}));
    let result = call(&mut session, "config.reload", json!({}));
    assert_eq!(result["failures"].as_array().unwrap().len(), 1);
}

#[test]
fn a_sequence_pending_at_the_reload_resolves_against_the_old_map() {
    let (_dir, mut session, file) = session(
        "pending",
        "[keys.document]\n\"ctrl-j a\" = \"config.list\"\n",
    );
    assert_eq!(command_fed(&mut session, "ctrl-j"), Value::Null);
    fs::write(
        &file,
        "[keys.document]\n\"ctrl-j a\" = \"config.get name=view.wrap\"\n",
    )
    .unwrap();
    call(&mut session, "config.reload", json!({}));
    assert_eq!(command_fed(&mut session, "a"), "config.list");
    assert_eq!(
        command_fed(&mut session, "ctrl-j a"),
        "config.get name=view.wrap"
    );
}

#[test]
fn navigation_state_survives_a_reload() {
    let (_dir, mut session, _) = session("nav", "");
    let before = call(&mut session, "nav.history", json!({}));
    call(&mut session, "config.reload", json!({}));
    assert_eq!(call(&mut session, "nav.history", json!({})), before);
}
