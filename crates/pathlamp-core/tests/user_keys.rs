//! User key bindings from `[keys.<context>]` in the configuration file,
//! through the dispatcher.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

fn session(name: &str, config: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-userkeys-{name}-"))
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

fn binding(session: &mut Session, context: &str, keys: &str) -> Option<Value> {
    let effective = call(session, "keys.effective", json!({"context": context}));
    effective["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["keys"] == keys)
        .cloned()
}

const CTRL_J: &str = "[keys.document]\n\"ctrl-j\" = \"config.get name=view.wrap\"\n";

#[test]
fn a_user_binding_dispatches_its_command_through_keys_feed() {
    let (_dir, mut session, _) = session("feed", CTRL_J);
    let fed = call(&mut session, "keys.feed", json!({"keys": "ctrl-j"}));
    assert_eq!(fed["dispatched"][0]["command"], "config.get name=view.wrap");
}

#[test]
fn keys_effective_shows_a_user_binding_with_origin_user() {
    let (_dir, mut session, _) = session("origin", CTRL_J);
    let b = binding(&mut session, "document", "ctrl-j").unwrap();
    assert_eq!(b["origin"], "user");
    assert_eq!(b["command"], "config.get name=view.wrap");
}

#[test]
fn an_unknown_command_is_reported_with_file_and_line_and_the_rest_loads() {
    let text = "[keys.document]\n\"ctrl-k\" = \"nope.nothing\"\n\"ctrl-j\" = \"config.list\"\n";
    let (_dir, mut session, file) = session("unknown", text);
    let issues = session.config_issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].file, file);
    assert_eq!(issues[0].line, Some(2));
    assert!(issues[0].message.contains("nope.nothing"));
    assert!(binding(&mut session, "document", "ctrl-k").is_none());
    assert_eq!(
        binding(&mut session, "document", "ctrl-j").unwrap()["origin"],
        "user"
    );
}

#[test]
fn unparsable_notation_is_reported_the_same_way_and_skipped() {
    let text = "[keys.document]\n\n\"ctrl-\" = \"config.list\"\n\"ctrl-j\" = \"config.list\"\n";
    let (_dir, mut session, file) = session("notation", text);
    let issues = session.config_issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].file, file);
    assert_eq!(issues[0].line, Some(3));
    assert!(binding(&mut session, "document", "ctrl-j").is_some());
}

#[test]
fn an_empty_command_unbinds_a_profile_binding() {
    let (_dir, mut session, _) = session("unbind", "[keys.document]\nj = \"\"\n");
    assert!(session.config_issues().is_empty());
    assert!(binding(&mut session, "document", "j").is_none());
    assert!(binding(&mut session, "document", "k").is_some());
}

#[test]
fn the_keys_tables_are_not_reported_as_unknown_options() {
    let (_dir, session, _) = session(
        "noopt",
        "view.wrap = false\n[keys.document]\nx = \"config.list\"\n",
    );
    assert_eq!(session.config_issues(), []);
}

#[test]
fn a_file_with_no_keys_leaves_the_profile_untouched() {
    let (_dir, mut session, _) = session("none", "view.wrap = false\n");
    assert_eq!(
        binding(&mut session, "document", "j").unwrap()["origin"],
        "profile:vi"
    );
}
