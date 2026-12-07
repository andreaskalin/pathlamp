//! `user.send` through the session (ext 3, send-ui): the parameter
//! schema `rpc.discover` serves lists the configured targets and the
//! template names, so `prompt.complete` offers them, and `config.reload`
//! refreshes it; a refusal that needs no program or no selection;
//! a `[commands.send]` declaration replaces the command. Starting the
//! tools is tested on the binary (`crates/codeless/tests/send_ui.rs`),
//! where `PATH` can be set and there is a real selection.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

type Register = fn(&mut Registry) -> Result<(), RegisterError>;

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// Stand-ins for the client's `sel.get`.
fn selection(registry: &mut Registry) -> Result<(), RegisterError> {
    stand_in(registry, || {
        Ok(json!({"range": {"start": {"line": 3}}, "text": "fn main() {}"}))
    })
}

fn no_selection(registry: &mut Registry) -> Result<(), RegisterError> {
    stand_in(registry, || {
        Err(Error::nothing_to_do("sel.none", "nothing is selected"))
    })
}

fn no_client(registry: &mut Registry) -> Result<(), RegisterError> {
    stand_in(registry, || {
        Err(Error::no_client("view.no_client", "no client is attached"))
    })
}

fn stand_in(
    registry: &mut Registry,
    answer: fn() -> Result<Value, Error>,
) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new("sel.get", Layer::View, Stability::Unstable, "A selection."),
        move |_: NoParams| answer(),
    )
}

/// A configuration directory, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-sendui-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Config {
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    fn user_file(&self) -> PathBuf {
        self.dir.join("config.toml")
    }

    fn write(&self, text: &str) {
        fs::write(self.user_file(), text).unwrap();
    }

    fn session(&self, text: &str) -> Session {
        self.session_with(text, selection)
    }

    fn session_with(&self, text: &str, client: Register) -> Session {
        self.write(text);
        Session::with_config(
            &[client],
            load(ConfigSpec {
                file: Some(self.user_file()),
                ..ConfigSpec::default()
            }),
        )
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn error_kind(session: &mut Session, method: &str, params: Value) -> (i32, String) {
    let error = session
        .dispatch(method, params)
        .expect_err("refused before anything starts");
    (error.code(), error.kind().to_owned())
}

/// The `rpc.discover` entry of `name`.
fn discovered(session: &mut Session, name: &str) -> Value {
    session.dispatch("rpc.discover", json!({})).unwrap()["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == name)
        .cloned()
        .unwrap_or_else(|| panic!("{name} is not discovered"))
}

/// What `prompt.complete` offers for `line` with the cursor at its end.
fn completions(session: &mut Session, line: &str) -> Vec<String> {
    let result = session
        .dispatch(
            "prompt.complete",
            json!({"line": line, "cursor": line.chars().count()}),
        )
        .unwrap();
    result["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

const TABLES: &str = "[send.zellij]\npane_id = \"1\"\n[send.tmux]\npane = \"%1\"\n";

#[test]
fn the_schema_enumerates_the_targets_and_templates_and_completion_offers_them() {
    let config = Config::new("schema");
    let mut session = config.session(&format!(
        "{TABLES}[send.templates.review]\ntext = \"Review {{selection}}\"\n"
    ));
    let entry = discovered(&mut session, "user.send");
    let schema = entry["params"].to_string();
    for name in ["tmux", "zellij", "refactor", "explain", "fix", "review"] {
        assert!(schema.contains(&format!("\"{name}\"")), "{name}: {schema}");
    }
    assert_eq!(
        completions(&mut session, "user.send template="),
        ["explain", "fix", "refactor", "review"]
    );
    assert_eq!(
        completions(&mut session, "user.send target="),
        ["tmux", "zellij"]
    );
    assert_eq!(
        completions(&mut session, "user.send template=r"),
        ["refactor", "review"]
    );
}

#[test]
fn a_reload_with_a_new_template_or_target_refreshes_the_enumeration() {
    let config = Config::new("reload");
    let mut session = config.session("[send.zellij]\npane_id = \"1\"\n");
    assert_eq!(completions(&mut session, "user.send target="), ["zellij"]);
    config.write(&format!(
        "{TABLES}[send.templates.review]\ntext = \"Review\"\n"
    ));
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(
        completions(&mut session, "user.send template=rev"),
        ["review"]
    );
    assert_eq!(
        completions(&mut session, "user.send target="),
        ["tmux", "zellij"]
    );
    assert!(
        discovered(&mut session, "user.send")["params"]
            .to_string()
            .contains("review")
    );
}

#[test]
fn a_target_that_is_not_configured_is_refused_before_anything_starts() {
    let config = Config::new("refused");
    let mut session = config.session("[send.zellij]\npane_id = \"1\"\n");
    assert_eq!(
        error_kind(&mut session, "user.send", json!({"target": "tmux"})),
        (1001, "send.unknown_target".to_owned())
    );
    assert_eq!(
        error_kind(&mut session, "user.send", json!({"template": "nothing"})),
        (1001, "send.unknown_template".to_owned())
    );
    let mut session = config.session("");
    assert_eq!(
        error_kind(&mut session, "user.send", json!({})),
        (1004, "send.no_target".to_owned())
    );
}

#[test]
fn a_declaration_replaces_the_shipped_command_until_it_is_removed() {
    let config = Config::new("declared");
    let mut session = config.session(&format!("{TABLES}[commands.send]\nrun = \"true\"\n"));
    assert_eq!(session.config_issues(), []);
    // The declared one takes no parameters.
    let handle = session.dispatch("user.send", json!({})).unwrap();
    assert_eq!(handle["state"], "running", "{handle}");
    assert!(
        !discovered(&mut session, "user.send")["params"]
            .to_string()
            .contains("zellij")
    );

    config.write(TABLES);
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(
        completions(&mut session, "user.send target="),
        ["tmux", "zellij"]
    );
}

#[test]
fn the_selections_refusals_are_passed_on_as_they_are() {
    let config = Config::new("selection");
    let tables = "[send.zellij]\npane_id = \"1\"\n";
    let mut session = config.session_with(tables, no_selection);
    assert_eq!(
        error_kind(&mut session, "user.send", json!({})),
        (1002, "sel.none".to_owned())
    );
    let mut session = config.session_with(tables, no_client);
    assert_eq!(
        error_kind(&mut session, "user.send", json!({})),
        (1006, "view.no_client".to_owned())
    );
}
