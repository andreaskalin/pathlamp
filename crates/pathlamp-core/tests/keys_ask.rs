//! The key context `ask` through the dispatcher: `keys.effective`,
//! `keys.bind` and a user file's `[keys.ask]` (P44).

use std::fs;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

const YES: &str = "view.answer answer=yes";
const NO: &str = "view.answer answer=no";

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn bindings(session: &mut Session) -> Vec<Value> {
    call(session, "keys.effective", json!({ "context": "ask" }))["bindings"]
        .as_array()
        .unwrap()
        .clone()
}

fn binding(session: &mut Session, keys: &str) -> Value {
    bindings(session)
        .into_iter()
        .find(|b| b["keys"] == keys)
        .unwrap_or_else(|| panic!("no binding for {keys} in ask"))
}

#[test]
fn keys_effective_lists_the_rows_of_ask_from_the_base_layer_in_every_profile() {
    let mut session = Session::new();
    for profile in ["vi", "emacs", "less"] {
        call(&mut session, "keys.profile", json!({ "name": profile }));
        assert_eq!(binding(&mut session, "y")["command"], YES, "{profile}");
        for keys in ["<char>", "esc", "enter", "tab", "space", "left", "f1"] {
            let row = binding(&mut session, keys);
            assert_eq!(row["command"], NO, "{profile}: {keys}");
            assert_eq!(row["origin"], "base", "{profile}: {keys}");
            assert_eq!(row["context"], "ask", "{profile}: {keys}");
        }
        for row in bindings(&mut session) {
            assert_eq!(row["context"], "ask", "nothing falls through: {row}");
            assert_eq!(row["group"], "links", "{row}");
            assert!(!row["label"].as_str().unwrap_or("").is_empty(), "{row}");
        }
    }
}

#[test]
fn keys_bind_and_keys_unbind_take_the_context_ask() {
    let mut session = Session::new();
    call(
        &mut session,
        "keys.bind",
        json!({ "context": "ask", "keys": "j", "command": YES }),
    );
    let row = binding(&mut session, "j");
    assert_eq!(
        (row["command"].clone(), row["origin"].clone()),
        (json!(YES), json!("user"))
    );
    call(
        &mut session,
        "keys.unbind",
        json!({ "context": "ask", "keys": "j" }),
    );
    assert!(bindings(&mut session).iter().all(|b| b["keys"] != "j"));
}

#[test]
fn a_user_file_binds_keys_in_ask() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-keys-ask-")
        .tempdir()
        .unwrap();
    let dir = temp.path().to_owned();
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("config.toml");
    fs::write(&file, "[keys.ask]\nj = \"config.list\"\n").unwrap();
    let mut session = Session::with_config(
        &[],
        load(ConfigSpec {
            file: Some(file),
            ..ConfigSpec::default()
        }),
    );
    let row = binding(&mut session, "j");
    assert_eq!(
        (row["command"].clone(), row["origin"].clone()),
        (json!("config.list"), json!("user"))
    );
}

#[test]
fn the_keys_of_ask_are_a_section_of_the_cheat_sheet_and_pass_the_lint() {
    let mut session = Session::new();
    let sheet = call(
        &mut session,
        "keys.effective",
        json!({ "format": "markdown" }),
    );
    assert!(
        sheet["markdown"].as_str().unwrap().contains("## ask\n"),
        "{sheet}"
    );
    let lint = call(&mut session, "keys.lint", json!({}));
    assert_eq!(lint["errors"], json!([]));
}
