//! The option `keys.profile`: the key profile is chosen like any
//! option, and the keymap follows it, through the dispatcher.

use std::fs;
use std::path::PathBuf;

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_keymap::PROFILE_NAMES;
use serde_json::{Value, json};

fn session_with(
    name: &str,
    config: &str,
    settings: &[&str],
) -> (tempfile::TempDir, Session, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("codeless-keyprofile-{name}-"))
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
            settings: settings.iter().map(|s| (*s).to_owned()).collect(),
            ..ConfigSpec::default()
        }),
    );
    (temp, session, file)
}

fn session(name: &str, config: &str) -> (tempfile::TempDir, Session, PathBuf) {
    session_with(name, config, &[])
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn bindings(session: &mut Session) -> Vec<Value> {
    let effective = call(session, "keys.effective", json!({"context": "document"}));
    effective["bindings"].as_array().unwrap().clone()
}

fn binding(session: &mut Session, keys: &str) -> Option<Value> {
    bindings(session).into_iter().find(|b| b["keys"] == keys)
}

fn fed(session: &mut Session, keys: &str) -> Vec<Value> {
    call(session, "keys.feed", json!({"keys": keys}))["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].clone())
        .collect()
}

fn option(session: &mut Session) -> Value {
    call(session, "config.get", json!({"name": "keys.profile"}))
}

fn source(session: &mut Session) -> Value {
    call(session, "config.sources", json!({}))["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "keys.profile")
        .unwrap()
        .clone()
}

/// A key bound in the emacs profile and not in the vi profile.
const EMACS_ONLY: &str = "ctrl-v";

fn origins(session: &mut Session) -> Vec<String> {
    let mut origins: Vec<String> = bindings(session)
        .iter()
        .map(|b| b["origin"].as_str().unwrap().to_owned())
        .filter(|o| o.starts_with("profile:"))
        .collect();
    origins.dedup();
    origins
}

#[test]
fn the_option_type_has_the_names_of_the_shipped_profiles() {
    let (_dir, mut session, _) = session("names", "");
    let listed = call(&mut session, "config.list", json!({}));
    let entry = listed["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "keys.profile")
        .expect("the option is listed")
        .clone();
    fn strings(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    match (key.as_str(), inner) {
                        ("const", Value::String(s)) => out.push(s.clone()),
                        ("enum", Value::Array(items)) => {
                            out.extend(items.iter().filter_map(|i| i.as_str().map(String::from)));
                        }
                        _ => strings(inner, out),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| strings(i, out)),
            _ => {}
        }
    }
    let mut names = Vec::new();
    strings(&entry["schema"], &mut names);
    names.sort();
    let mut shipped: Vec<String> = PROFILE_NAMES.iter().map(|n| (*n).to_owned()).collect();
    shipped.sort();
    assert_eq!(names, shipped);
    assert_eq!(entry["default"], "vi");
}

#[test]
fn with_no_configuration_the_profile_is_vi() {
    let (_dir, mut session, _) = session("default", "");
    assert_eq!(option(&mut session), "vi");
    assert_eq!(origins(&mut session), ["profile:vi"]);
    assert_eq!(source(&mut session)["layer"], "built-in");
}

#[test]
fn a_user_file_chooses_the_profile_and_the_sources_name_its_line() {
    let (_dir, mut session, file) =
        session("file", "view.wrap = false\nkeys.profile = \"emacs\"\n");
    assert_eq!(option(&mut session), "emacs");
    assert_eq!(origins(&mut session), ["profile:emacs"]);
    let source = source(&mut session);
    assert_eq!(source["layer"], "user");
    assert_eq!(source["file"], file.to_str().unwrap());
    assert_eq!(source["line"], 2);
}

#[test]
fn the_option_under_the_keys_table_beside_a_context_table_applies_with_both() {
    let (_dir, mut session, file) = session(
        "table",
        "[keys]\nprofile = \"emacs\"\n[keys.document]\n\"ctrl-j\" = \"config.list\"\n",
    );
    assert_eq!(option(&mut session), "emacs");
    assert_eq!(binding(&mut session, "ctrl-j").unwrap()["origin"], "user");
    assert!(binding(&mut session, EMACS_ONLY).unwrap()["origin"] == "profile:emacs");
    assert_eq!(source(&mut session)["line"], 2);
    assert_eq!(source(&mut session)["file"], file.to_str().unwrap());
    let reloaded = call(&mut session, "config.reload", json!({}));
    assert_eq!(reloaded["failures"], json!([]));
}

#[test]
fn set_keys_profile_on_the_command_line_starts_on_that_profile() {
    let (_dir, mut session, _) = session_with(
        "setflag",
        "keys.profile = \"emacs\"\n",
        &["keys.profile=less"],
    );
    assert_eq!(option(&mut session), "less");
    assert_eq!(origins(&mut session), ["profile:less"]);
    assert_eq!(source(&mut session)["layer"], "command-line");
}

#[test]
fn config_set_swaps_the_profile_and_sources_say_runtime() {
    let (_dir, mut session, _) = session("set", "");
    assert_eq!(fed(&mut session, EMACS_ONLY), Vec::<Value>::new());
    call(
        &mut session,
        "config.set",
        json!({"name": "keys.profile", "value": "emacs"}),
    );
    assert_eq!(origins(&mut session), ["profile:emacs"]);
    assert_eq!(fed(&mut session, EMACS_ONLY).len(), 1);
    assert_eq!(source(&mut session)["layer"], "runtime");
}

#[test]
fn the_command_sets_the_option_and_the_result_stays_empty() {
    let (_dir, mut session, _) = session("command", "");
    assert_eq!(
        call(&mut session, "keys.profile", json!({"name": "less"})),
        json!({})
    );
    assert_eq!(option(&mut session), "less");
    assert_eq!(origins(&mut session), ["profile:less"]);
    assert_eq!(source(&mut session)["layer"], "runtime");
}

#[test]
fn a_swap_leaves_the_user_layer_as_it_is() {
    let (_dir, mut session, _) = session("user", "[keys.document]\n\"ctrl-j\" = \"config.list\"\n");
    call(
        &mut session,
        "keys.bind",
        json!({"context": "document", "keys": "ctrl-k", "command": "config.list"}),
    );
    call(
        &mut session,
        "config.set",
        json!({"name": "keys.profile", "value": "emacs"}),
    );
    assert_eq!(binding(&mut session, "ctrl-j").unwrap()["origin"], "user");
    assert_eq!(binding(&mut session, "ctrl-k").unwrap()["origin"], "user");
}

#[test]
fn a_reload_with_the_file_changed_to_another_profile_swaps_it() {
    let (_dir, mut session, file) = session("reload", "");
    fs::write(&file, "keys.profile = \"emacs\"\n").unwrap();
    let result = call(&mut session, "config.reload", json!({}));
    assert_eq!(result["failures"], json!([]));
    assert_eq!(option(&mut session), "emacs");
    assert_eq!(origins(&mut session), ["profile:emacs"]);
    assert_eq!(fed(&mut session, EMACS_ONLY).len(), 1);
}

#[test]
fn a_sequence_pending_at_the_swap_resolves_against_the_old_bindings() {
    let (_dir, mut session, file) = session("pending", "");
    let top = binding(&mut session, "g g").expect("vi binds g g")["command"].clone();
    assert_eq!(fed(&mut session, "g"), Vec::<Value>::new());
    fs::write(&file, "keys.profile = \"emacs\"\n").unwrap();
    call(&mut session, "config.reload", json!({}));
    assert_eq!(fed(&mut session, "g"), [top]);
    assert_eq!(origins(&mut session), ["profile:emacs"]);
}

#[test]
fn a_sequence_pending_at_a_config_set_resolves_against_the_old_bindings() {
    let (_dir, mut session, _) = session("pending-set", "");
    let top = binding(&mut session, "g g").unwrap()["command"].clone();
    assert_eq!(fed(&mut session, "g"), Vec::<Value>::new());
    call(
        &mut session,
        "config.set",
        json!({"name": "keys.profile", "value": "emacs"}),
    );
    assert_eq!(fed(&mut session, "g"), [top]);
    assert_eq!(origins(&mut session), ["profile:emacs"]);
}

#[test]
fn an_unknown_profile_in_the_file_is_a_failure_and_the_vi_keys_stay() {
    let (_dir, mut session, file) = session("nano", "view.wrap = false\nkeys.profile = \"nano\"\n");
    let result = call(&mut session, "config.reload", json!({}));
    let failures = result["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0]["file"], file.to_str().unwrap());
    assert_eq!(failures[0]["line"], 2);
    assert_eq!(option(&mut session), "vi");
    assert_eq!(origins(&mut session), ["profile:vi"]);
    assert!(binding(&mut session, "j").is_some());
}

#[test]
fn an_unknown_name_is_refused_by_the_set_and_by_the_command() {
    let (_dir, mut session, _) = session("refuse", "");
    let error = session
        .dispatch(
            "config.set",
            json!({"name": "keys.profile", "value": "nano"}),
        )
        .unwrap_err();
    assert_eq!(error.code(), -32602);
    assert_eq!(error.kind(), "config.invalid_value");
    assert_eq!(option(&mut session), "vi");
    assert_eq!(origins(&mut session), ["profile:vi"]);
    let error = session
        .dispatch("keys.profile", json!({"name": "nano"}))
        .unwrap_err();
    assert_eq!(error.code(), -32602);
    assert_eq!(error.kind(), "keys.unknown_profile");
    assert_eq!(option(&mut session), "vi");
}

#[test]
fn config_set_of_another_option_keeps_a_runtime_profile() {
    let (_dir, mut session, _) = session("other", "");
    call(&mut session, "keys.profile", json!({"name": "less"}));
    call(
        &mut session,
        "config.set",
        json!({"name": "view.wrap", "value": false}),
    );
    assert_eq!(origins(&mut session), ["profile:less"]);
}
