//! `user.send_zellij` and `user.send_tmux` through the session (ext 3,
//! send-adapters): the `[send.<tool>]` tables read from the user file,
//! their problems as configuration issues with the file and the line,
//! `config.reload`, the refusals that need no program, and the shipped
//! commands listed once. Starting the tools is tested on the binary
//! (`crates/codeless/tests/send.rs`), where `PATH` can be set.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_core::config_files::{ConfigSpec, load};
use codeless_core::{SendEnv, Session};
use serde_json::{Value, json};

/// A configuration directory, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-send-{name}-{}-{}",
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
        self.write(text);
        Session::with_config(
            &[],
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

/// A session over `text` whose `KITTY_LISTEN_ON` is `listen_on`, and
/// no other variable is set.
fn session_with_listen_on(config: &Config, text: &str, listen_on: Option<&str>) -> Session {
    let mut session = config.session(text);
    let listen_on = listen_on.map(std::ffi::OsString::from);
    session
        .state_mut::<SendEnv>()
        .expect("the send environment slot")
        .install(Box::new(move |name| {
            (name == "KITTY_LISTEN_ON")
                .then(|| listen_on.clone())
                .flatten()
        }));
    session
}

/// The lines of the issues in the user file; it must hold all of them.
fn issue_lines(config: &Config, session: &Session) -> Vec<Option<usize>> {
    let issues = session.config_issues();
    for issue in issues {
        assert_eq!(issue.file, config.user_file(), "{issues:?}");
    }
    issues.iter().map(|issue| issue.line).collect()
}

fn error_kind(session: &mut Session, method: &str, params: Value) -> (i32, String) {
    let error = session
        .dispatch(method, params)
        .expect_err("refused before anything starts");
    (error.code(), error.kind().to_owned())
}

fn discovered(session: &mut Session, name: &str) -> usize {
    session.dispatch("rpc.discover", json!({})).unwrap()["methods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["name"] == name)
        .count()
}

#[test]
fn a_send_table_is_no_issue_and_the_templates_table_is_skipped() {
    let config = Config::new("clean");
    let session = config.session(
        "[send.zellij]\npane_id = \"terminal_3\"\nsubmit = true\n\
         [send.tmux]\npane = \"%3\"\n\
         [send.templates.mine]\ntext = \"do {selection}\"\n",
    );
    assert_eq!(session.config_issues(), []);
}

#[test]
fn a_submit_that_is_not_a_boolean_is_an_issue_with_the_file_and_the_line() {
    let config = Config::new("submit");
    let session = config.session("[send.zellij]\npane_id = \"terminal_3\"\nsubmit = \"later\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(3)]);
}

#[test]
fn a_key_the_table_does_not_have_is_an_issue_with_the_file_and_the_line() {
    let config = Config::new("key");
    let session = config.session("[send.tmux]\npane = \"%3\"\nwhere = \"left\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(3)]);
}

#[test]
fn a_target_that_starts_with_a_dash_is_an_issue_and_the_tool_has_no_target() {
    let config = Config::new("dash");
    let mut session = config.session("[send.tmux]\n\npane = \"-t%3\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(3)]);
    assert_eq!(
        error_kind(&mut session, "user.send_tmux", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}

#[test]
fn a_zellij_pane_id_of_another_shape_is_an_issue_and_zellij_has_no_target() {
    let config = Config::new("shape");
    let mut session = config.session("[send.zellij]\npane_id = \"pane3\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(2)]);
    assert_eq!(
        error_kind(&mut session, "user.send_zellij", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}

#[test]
fn no_table_is_1004_send_no_target_and_no_job() {
    let config = Config::new("none");
    let mut session = config.session("");
    for method in ["user.send_zellij", "user.send_tmux"] {
        assert_eq!(
            error_kind(&mut session, method, json!({"text": "hi"})),
            (1004, "send.no_target".to_owned()),
            "{method}"
        );
    }
    assert_eq!(
        session.dispatch("job.list", json!({})).unwrap()["jobs"],
        json!([])
    );
}

#[test]
fn issues_and_targets_are_read_again_on_config_reload() {
    let config = Config::new("reload");
    let mut session = config.session("[send.zellij]\npane_id = \"bad\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(2)]);

    config.write("[send.zellij]\npane_id = \"terminal_1\"\n");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(session.config_issues(), []);

    config.write("[send.zellij]\nsubmit = 3\n");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(issue_lines(&config, &session), [Some(2)]);
    assert_eq!(
        error_kind(&mut session, "user.send_zellij", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}

#[test]
fn the_shipped_commands_are_listed_once_and_a_declaration_replaces_one_until_removed() {
    let config = Config::new("shipped");
    let mut session = config.session("[commands.send_tmux]\nrun = \"true\"\n");
    assert_eq!(session.config_issues(), []);
    assert_eq!(discovered(&mut session, "user.send_zellij"), 1);
    assert_eq!(discovered(&mut session, "user.send_tmux"), 1);
    // The declared one takes no `text` and has no target to miss.
    let handle = session.dispatch("user.send_tmux", json!({})).unwrap();
    assert_eq!(handle["state"], "running", "{handle}");

    config.write("");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(discovered(&mut session, "user.send_tmux"), 1);
    assert_eq!(
        error_kind(&mut session, "user.send_tmux", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}

// ext 3, send-adapters-kitty-wezterm.

#[test]
fn the_kitty_and_wezterm_tables_are_no_issue() {
    let config = Config::new("kw-clean");
    let session = config.session(
        "[send.kitty]\nmatch = \"id:7\"\nto = \"unix:/tmp/kitty\"\nsubmit = true\n\
         [send.wezterm]\npane_id = 7\n",
    );
    assert_eq!(session.config_issues(), []);
}

#[test]
fn a_wezterm_pane_id_that_is_not_a_number_is_an_issue_and_wezterm_has_no_target() {
    let config = Config::new("kw-number");
    let mut session = config.session("[send.wezterm]\npane_id = \"seven\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(2)]);
    assert_eq!(
        error_kind(&mut session, "user.send_wezterm", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}

#[test]
fn a_kitty_target_that_starts_with_a_dash_is_an_issue_and_kitty_has_no_target() {
    let config = Config::new("kw-dash");
    let mut session =
        config.session("[send.kitty]\nmatch = \"-x\"\n\n[send.wezterm]\npane_id = 1\n");
    assert_eq!(issue_lines(&config, &session), [Some(2)]);
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}

#[test]
fn no_kitty_or_wezterm_table_is_1004_send_no_target() {
    let config = Config::new("kw-none");
    let mut session = config.session("");
    for method in ["user.send_kitty", "user.send_wezterm"] {
        assert_eq!(
            error_kind(&mut session, method, json!({"text": "hi"})),
            (1004, "send.no_target".to_owned()),
            "{method}"
        );
    }
}

#[test]
fn kitty_with_neither_to_nor_kitty_listen_on_is_1004_send_kitty_no_socket_naming_both() {
    let config = Config::new("kw-socket");
    let mut session = session_with_listen_on(&config, "[send.kitty]\nmatch = \"id:7\"\n", None);
    let error = session
        .dispatch("user.send_kitty", json!({"text": "hi"}))
        .expect_err("nothing is started");
    assert_eq!((error.code(), error.kind()), (1004, "send.kitty_no_socket"));
    let message = error.to_string();
    assert!(message.contains("`to`"), "{message}");
    assert!(message.contains("KITTY_LISTEN_ON"), "{message}");
    assert_eq!(
        session.dispatch("job.list", json!({})).unwrap()["jobs"],
        json!([])
    );

    // An empty variable is none.
    let mut session = session_with_listen_on(&config, "[send.kitty]\nmatch = \"id:7\"\n", Some(""));
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": "hi"})),
        (1004, "send.kitty_no_socket".to_owned())
    );
}

#[test]
fn an_empty_text_is_refused_before_the_socket_is_looked_for() {
    let config = Config::new("kw-empty");
    let mut session = session_with_listen_on(&config, "[send.kitty]\nmatch = \"id:7\"\n", None);
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": ""})),
        (1002, "send.empty".to_owned())
    );
}

#[test]
fn the_schema_of_user_send_lists_kitty_and_wezterm_when_they_are_configured() {
    let config = Config::new("kw-schema");
    let mut session = config.session(
        "[send.kitty]\nmatch = \"id:7\"\nto = \"unix:/tmp/k\"\n[send.wezterm]\npane_id = 7\n",
    );
    let methods = session.dispatch("rpc.discover", json!({})).unwrap();
    let entry = methods["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "user.send")
        .unwrap()
        .clone();
    let schema = entry["params"].to_string();
    for name in ["kitty", "wezterm"] {
        assert!(schema.contains(&format!("\"{name}\"")), "{name}: {schema}");
    }
}

#[test]
fn a_declaration_named_send_kitty_replaces_the_shipped_command_until_it_is_removed() {
    let config = Config::new("kw-declared");
    let mut session = config.session("[commands.send_kitty]\nrun = \"true\"\n");
    assert_eq!(session.config_issues(), []);
    for name in ["user.send_kitty", "user.send_wezterm"] {
        assert_eq!(discovered(&mut session, name), 1, "{name}");
    }
    let handle = session.dispatch("user.send_kitty", json!({})).unwrap();
    assert_eq!(handle["state"], "running", "{handle}");

    config.write("");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(discovered(&mut session, "user.send_kitty"), 1);
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
}
