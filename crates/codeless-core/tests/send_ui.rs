//! `user.send` through the session (ext 3, send-ui, send-pane): the
//! parameter schema `rpc.discover` serves lists the four tools, with no
//! configuration at all, and the template names, so `prompt.complete`
//! offers them, and `config.reload` refreshes the names; the tool a
//! send uses comes from the panes set with `user.send_pane`; a refusal
//! that needs no program or no selection;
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

const TABLES: &str = "[send.zellij]\nsubmit = false\n[send.tmux]\nsubmit = false\n";

const ALL_TOOLS: [&str; 4] = ["kitty", "tmux", "wezterm", "zellij"];

fn set_pane(session: &mut Session, tool: &str, pane: &str) {
    session
        .dispatch("user.send_pane", json!({"tool": tool, "pane": pane}))
        .unwrap();
}

#[test]
fn the_schema_enumerates_the_four_tools_and_the_templates_and_completion_offers_them() {
    let config = Config::new("schema");
    let mut session = config.session("[send.templates.review]\ntext = \"Review {selection}\"\n");
    let entry = discovered(&mut session, "user.send");
    let schema = entry["params"].to_string();
    for name in [
        "kitty", "tmux", "wezterm", "zellij", "refactor", "explain", "fix", "review",
    ] {
        assert!(schema.contains(&format!("\"{name}\"")), "{name}: {schema}");
    }
    assert_eq!(
        completions(&mut session, "user.send template="),
        ["explain", "fix", "refactor", "review"]
    );
    assert_eq!(completions(&mut session, "user.send target="), ALL_TOOLS);
    assert_eq!(
        completions(&mut session, "user.send template=r"),
        ["refactor", "review"]
    );
}

#[test]
fn a_reload_with_a_new_template_refreshes_the_enumeration_and_the_tools_stay() {
    let config = Config::new("reload");
    let mut session = config.session("");
    assert_eq!(completions(&mut session, "user.send target="), ALL_TOOLS);
    config.write(&format!(
        "{TABLES}[send.templates.review]\ntext = \"Review\"\n"
    ));
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(
        completions(&mut session, "user.send template=rev"),
        ["review"]
    );
    assert_eq!(completions(&mut session, "user.send target="), ALL_TOOLS);
    assert!(
        discovered(&mut session, "user.send")["params"]
            .to_string()
            .contains("review")
    );
}

#[test]
fn a_target_that_is_no_tool_or_a_template_that_is_none_is_refused_before_anything_starts() {
    let config = Config::new("refused");
    let mut session = config.session("");
    set_pane(&mut session, "zellij", "1");
    assert_eq!(
        error_kind(&mut session, "user.send", json!({"target": "screen"})),
        (1001, "send.unknown_target".to_owned())
    );
    assert_eq!(
        error_kind(&mut session, "user.send", json!({"template": "nothing"})),
        (1001, "send.unknown_template".to_owned())
    );
}

#[test]
fn with_no_pane_set_a_send_is_1004_naming_user_send_pane_and_starts_nothing() {
    let config = Config::new("nopane");
    let mut session = config.session("");
    for params in [json!({}), json!({"target": "tmux"}), json!({"dry": true})] {
        let error = session
            .dispatch("user.send", params.clone())
            .expect_err("no pane");
        assert_eq!(
            (error.code(), error.kind()),
            (1004, "send.no_target"),
            "{params}"
        );
        assert!(error.to_string().contains("user.send_pane"), "{error}");
    }
    assert_eq!(
        session.dispatch("job.list", json!({})).unwrap()["jobs"],
        json!([])
    );
}

#[test]
fn with_one_tools_pane_set_it_is_the_tool_and_with_two_and_no_send_yet_it_is_1004_naming_both() {
    let config = Config::new("which");
    let mut session = config.session("");
    set_pane(&mut session, "tmux", "%3");
    let dry = session.dispatch("user.send", json!({"dry": true})).unwrap();
    assert_eq!(dry["target"], "tmux", "{dry}");

    set_pane(&mut session, "zellij", "terminal_3");
    let error = session
        .dispatch("user.send", json!({"dry": true}))
        .expect_err("two tools have a pane");
    assert_eq!((error.code(), error.kind()), (1004, "send.no_target"));
    assert_eq!(error.data("targets"), Some(&json!(["tmux", "zellij"])));
}

#[test]
fn a_pane_given_to_a_send_stands_in_for_a_set_one_and_a_bad_one_is_1001() {
    let config = Config::new("param");
    let mut session = config.session("");
    let dry = session
        .dispatch(
            "user.send",
            json!({"dry": true, "target": "kitty", "pane": "id:7"}),
        )
        .unwrap();
    assert_eq!(dry["target"], "kitty", "{dry}");
    assert_eq!(
        error_kind(
            &mut session,
            "user.send",
            json!({"dry": true, "target": "zellij", "pane": "window"})
        ),
        (1001, "send.invalid_pane".to_owned())
    );
}

#[test]
fn a_declaration_replaces_the_shipped_command_until_it_is_removed() {
    let config = Config::new("declared");
    let mut session = config.session("[commands.send]\nrun = \"true\"\n");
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
    assert_eq!(completions(&mut session, "user.send target="), ALL_TOOLS);
}

#[test]
fn the_selections_refusals_are_passed_on_as_they_are() {
    let config = Config::new("selection");
    let mut session = config.session_with("", no_selection);
    set_pane(&mut session, "zellij", "1");
    assert_eq!(
        error_kind(&mut session, "user.send", json!({})),
        (1002, "sel.none".to_owned())
    );
    let mut session = config.session_with("", no_client);
    set_pane(&mut session, "zellij", "1");
    assert_eq!(
        error_kind(&mut session, "user.send", json!({})),
        (1006, "view.no_client".to_owned())
    );
}
