//! `user.send_zellij`, `user.send_tmux`, `user.send_kitty`,
//! `user.send_wezterm` and `user.send_pane` through the session (ext 3,
//! send-adapters, send-adapters-kitty-wezterm, send-pane): the pane of
//! a tool is set for the session and never read from a file, the
//! `[send.<tool>]` tables hold `submit` (and kitty's `to`), their
//! problems are configuration issues with the file and the line,
//! `config.reload` leaves a pane as it is, the refusals that need no
//! program, and the shipped commands listed once. Starting the tools is tested on the binary
//! (`crates/pathlamp/tests/send.rs`), where `PATH` can be set.
//!
//! Setting a zellij pane is a job that runs `zellij` (send-panes-zellij),
//! and setting a tmux pane one that runs `tmux` (send-panes-tmux), so the
//! tests that set a pane and look at it here use kitty and wezterm;
//! the pairing and the check are `crates/pathlamp/tests/send_panes.rs`'s
//! and `crates/pathlamp/tests/send_panes_tmux.rs`'s.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;

use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{SendEnv, Session};
use pathlamp_ext::send::{Tool, check_pane};
use proptest::prelude::*;
use serde_json::{Value, json};

/// A configuration directory, removed when dropped.
struct Config {
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

impl Config {
    fn new(name: &str) -> Config {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-send-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(&dir).unwrap();
        Config {
            _temp: temp,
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

fn set_pane(session: &mut Session, tool: &str, pane: &str) -> Value {
    session
        .dispatch("user.send_pane", json!({"tool": tool, "pane": pane}))
        .unwrap_or_else(|error| panic!("{tool} {pane}: {error}"))
}

fn no_jobs(session: &mut Session) {
    assert_eq!(
        session.dispatch("job.list", json!({})).unwrap()["jobs"],
        json!([])
    );
}

#[test]
fn a_send_table_is_no_issue_and_the_templates_table_is_skipped() {
    let config = Config::new("clean");
    let session = config.session(
        "[send.zellij]\nsubmit = true\n\
         [send.tmux]\n\
         [send.templates.mine]\ntext = \"do {selection}\"\n",
    );
    assert_eq!(session.config_issues(), []);
}

#[test]
fn a_submit_that_is_not_a_boolean_is_an_issue_with_the_file_and_the_line() {
    let config = Config::new("submit");
    let session = config.session("[send.zellij]\n\nsubmit = \"later\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(3)]);
}

#[test]
fn a_key_the_table_does_not_have_is_an_issue_with_the_file_and_the_line() {
    let config = Config::new("key");
    let session = config.session("[send.tmux]\nsubmit = true\nwhere = \"left\"\n");
    assert_eq!(issue_lines(&config, &session), [Some(3)]);
}

#[test]
fn a_table_never_gives_a_tool_a_pane_whatever_keys_it_has() {
    let config = Config::new("nopane");
    let mut session = config.session(
        "[send.zellij]\npane_id = \"terminal_3\"\nsubmit = true\n\
         [send.tmux]\npane = \"%3\"\n\
         [send.kitty]\nmatch = \"id:7\"\n\
         [send.wezterm]\npane_id = 7\n",
    );
    // Each pane key is reported as any unknown key is, and none is read.
    assert_eq!(
        issue_lines(&config, &session),
        [Some(2), Some(5), Some(7), Some(9)]
    );
    for method in [
        "user.send_zellij",
        "user.send_tmux",
        "user.send_kitty",
        "user.send_wezterm",
    ] {
        assert_eq!(
            error_kind(&mut session, method, json!({"text": "hi"})),
            (1004, "send.no_target".to_owned()),
            "{method}"
        );
    }
    assert_eq!(
        session.dispatch("user.send_pane", json!({})).unwrap()["panes"],
        json!([])
    );
}

// Criterion: `user.send_pane` sets and reports the pane per tool.

#[test]
fn user_send_pane_reports_nothing_in_a_new_session_and_a_tool_with_no_pane_as_null() {
    let config = Config::new("report");
    let mut session = config.session("");
    assert_eq!(
        session.dispatch("user.send_pane", json!({})).unwrap(),
        json!({"panes": []})
    );
    assert_eq!(
        session
            .dispatch("user.send_pane", json!({"tool": "tmux"}))
            .unwrap(),
        json!({"tool": "tmux", "pane": null})
    );
}

#[test]
fn user_send_pane_sets_a_pane_per_tool_replaces_it_and_reports_each_tool_that_has_one() {
    let config = Config::new("set");
    let mut session = config.session("");
    assert_eq!(
        set_pane(&mut session, "wezterm", "7"),
        json!({"tool": "wezterm", "pane": "7"})
    );
    set_pane(&mut session, "kitty", "id:7");
    assert_eq!(
        session.dispatch("user.send_pane", json!({})).unwrap()["panes"],
        json!([
            {"tool": "kitty", "pane": "id:7"},
            {"tool": "wezterm", "pane": "7"},
        ])
    );
    set_pane(&mut session, "kitty", "id:9");
    assert_eq!(
        session
            .dispatch("user.send_pane", json!({"tool": "kitty"}))
            .unwrap(),
        json!({"tool": "kitty", "pane": "id:9"})
    );
}

#[test]
fn a_pane_the_tool_does_not_take_is_1001_send_invalid_pane_and_the_pane_set_before_stays() {
    let config = Config::new("invalid");
    let mut session = config.session("");
    set_pane(&mut session, "kitty", "id:3");
    for pane in [
        "-x",
        "",
        "window",
        "terminal_3\u{7}",
        "terminal_\n3",
        "pane3",
    ] {
        assert_eq!(
            error_kind(
                &mut session,
                "user.send_pane",
                json!({"tool": "zellij", "pane": pane})
            ),
            (1001, "send.invalid_pane".to_owned()),
            "{pane:?}"
        );
    }
    for (tool, pane) in [
        ("tmux", "-t%3"),
        ("kitty", "-x"),
        ("wezterm", "seven"),
        ("wezterm", "-1"),
    ] {
        assert_eq!(
            error_kind(
                &mut session,
                "user.send_pane",
                json!({"tool": tool, "pane": pane})
            ),
            (1001, "send.invalid_pane".to_owned()),
            "{tool} {pane:?}"
        );
    }
    assert_eq!(
        session.dispatch("user.send_pane", json!({})).unwrap()["panes"],
        json!([{"tool": "kitty", "pane": "id:3"}])
    );
}

#[test]
fn user_send_pane_with_a_pane_and_no_tool_or_an_unknown_tool_is_refused_and_sets_nothing() {
    let config = Config::new("badtool");
    let mut session = config.session("");
    assert!(
        session
            .dispatch("user.send_pane", json!({"pane": "terminal_3"}))
            .is_err()
    );
    assert_eq!(
        error_kind(
            &mut session,
            "user.send_pane",
            json!({"tool": "screen", "pane": "1"})
        ),
        (1001, "send.unknown_target".to_owned())
    );
    assert_eq!(
        session.dispatch("user.send_pane", json!({})).unwrap()["panes"],
        json!([])
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn a_string_user_send_pane_refuses_is_stored_nowhere_and_one_it_accepts_is_reported_as_it_is(
        pane in prop_oneof![
            ".{0,12}",
            "(terminal_|plugin_|-|%|id:)?[0-9a-z]{0,6}[\u{1}\u{7}\n ]?",
        ],
        tool in 0usize..4,
    ) {
        let tool_name = Tool::ALL[tool].table();
        // Setting a zellij or tmux pane that is one runs the tool.
        let lists = matches!(Tool::ALL[tool], Tool::Zellij | Tool::Tmux);
        prop_assume!(!lists || check_pane(Tool::ALL[tool], &pane).is_err());
        let config = Config::new("prop");
        let mut session = config.session("");
        let first = match tool_name {
            "zellij" | "tmux" => None,
            "kitty" => Some("id:1"),
            _ => Some("1"),
        };
        if let Some(first) = first {
            set_pane(&mut session, tool_name, first);
        }
        let result = session.dispatch("user.send_pane", json!({"tool": tool_name, "pane": pane}));
        let reported = session
            .dispatch("user.send_pane", json!({"tool": tool_name}))
            .unwrap();
        if check_pane(Tool::ALL[tool], &pane).is_ok() {
            prop_assert!(result.is_ok(), "{:?}", result.err());
            prop_assert_eq!(&reported["pane"], &json!(pane));
        } else {
            let error = result.expect_err("refused");
            prop_assert_eq!(error.code(), 1001);
            prop_assert_eq!(error.kind(), "send.invalid_pane");
            prop_assert_eq!(&reported["pane"], &json!(first));
        }
    }
}

// Criterion: no pane is an error, never a guess.

#[test]
fn no_pane_is_1004_send_no_target_naming_user_send_pane_and_no_job() {
    let config = Config::new("none");
    let mut session = config.session("[send.zellij]\nsubmit = true\n");
    for method in [
        "user.send_zellij",
        "user.send_tmux",
        "user.send_kitty",
        "user.send_wezterm",
    ] {
        let error = session
            .dispatch(method, json!({"text": "hi"}))
            .expect_err("no pane");
        assert_eq!(
            (error.code(), error.kind()),
            (1004, "send.no_target"),
            "{method}"
        );
        assert!(error.to_string().contains("user.send_pane"), "{error}");
    }
    no_jobs(&mut session);
}

#[test]
fn a_pane_that_is_not_one_given_to_a_send_is_1001_and_nothing_starts() {
    let config = Config::new("badpane");
    let mut session = config.session("");
    set_pane(&mut session, "wezterm", "3");
    for pane in ["-x", "", "window", "terminal_3\u{7}"] {
        assert_eq!(
            error_kind(
                &mut session,
                "user.send_zellij",
                json!({"text": "hi", "pane": pane})
            ),
            (1001, "send.invalid_pane".to_owned()),
            "{pane:?}"
        );
    }
    assert_eq!(
        error_kind(
            &mut session,
            "user.send",
            json!({"target": "tmux", "pane": "-t%3"})
        ),
        (1001, "send.invalid_pane".to_owned())
    );
    no_jobs(&mut session);
}

#[test]
fn a_pane_set_stays_through_config_reload_and_the_files_issues_are_read_again() {
    let config = Config::new("reload");
    let mut session = config.session("[send.zellij]\nsubmit = 3\n");
    assert_eq!(issue_lines(&config, &session), [Some(2)]);
    set_pane(&mut session, "wezterm", "1");

    config.write("[send.zellij]\nsubmit = true\n");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(session.config_issues(), []);
    config.write("");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(
        session
            .dispatch("user.send_pane", json!({"tool": "wezterm"}))
            .unwrap(),
        json!({"tool": "wezterm", "pane": "1"})
    );
}

#[test]
fn two_sessions_from_the_same_configuration_keep_each_its_own_panes() {
    let config = Config::new("two");
    let mut first = config.session("[send.zellij]\nsubmit = true\n");
    let mut second = config.session("[send.zellij]\nsubmit = true\n");
    set_pane(&mut first, "wezterm", "3");
    set_pane(&mut second, "wezterm", "5");
    for (session, want) in [(&mut first, "3"), (&mut second, "5")] {
        assert_eq!(
            session
                .dispatch("user.send_pane", json!({"tool": "wezterm"}))
                .unwrap()["pane"],
            want
        );
    }
}

#[test]
fn the_shipped_commands_are_listed_once_and_a_declaration_replaces_one_until_removed() {
    let config = Config::new("shipped");
    let mut session = config.session("[commands.send_tmux]\nrun = \"true\"\n");
    assert_eq!(session.config_issues(), []);
    for name in ["user.send_zellij", "user.send_tmux", "user.send_pane"] {
        assert_eq!(discovered(&mut session, name), 1, "{name}");
    }
    // The declared one takes no `text` and needs no pane.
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
        "[send.kitty]\nto = \"unix:/nonexistent/kitty\"\nsubmit = true\n[send.wezterm]\nsubmit = false\n",
    );
    assert_eq!(session.config_issues(), []);
}

#[test]
fn kitty_with_neither_to_nor_kitty_listen_on_is_1004_send_kitty_no_socket_naming_both() {
    let config = Config::new("kw-socket");
    let mut session = session_with_listen_on(&config, "", None);
    set_pane(&mut session, "kitty", "id:7");
    let error = session
        .dispatch("user.send_kitty", json!({"text": "hi"}))
        .expect_err("nothing is started");
    assert_eq!((error.code(), error.kind()), (1004, "send.kitty_no_socket"));
    let message = error.to_string();
    assert!(message.contains("`to`"), "{message}");
    assert!(message.contains("KITTY_LISTEN_ON"), "{message}");
    no_jobs(&mut session);

    // An empty variable is none.
    let mut session = session_with_listen_on(&config, "", Some(""));
    set_pane(&mut session, "kitty", "id:7");
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": "hi"})),
        (1004, "send.kitty_no_socket".to_owned())
    );
}

#[test]
fn a_kitty_to_that_starts_with_a_dash_is_an_issue_and_kitty_is_not_sent_through() {
    let config = Config::new("kw-to");
    let mut session = session_with_listen_on(
        &config,
        "[send.kitty]\nto = \"--password\"\n",
        Some("unix:/nonexistent/env"),
    );
    assert_eq!(issue_lines(&config, &session), [Some(2)]);
    set_pane(&mut session, "kitty", "id:7");
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": "hi"})),
        (1004, "send.no_target".to_owned())
    );
    no_jobs(&mut session);
}

#[test]
fn an_empty_text_is_refused_before_the_socket_is_looked_for() {
    let config = Config::new("kw-empty");
    let mut session = session_with_listen_on(&config, "", None);
    set_pane(&mut session, "kitty", "id:7");
    assert_eq!(
        error_kind(&mut session, "user.send_kitty", json!({"text": ""})),
        (1002, "send.empty".to_owned())
    );
}

#[test]
fn the_schema_of_user_send_lists_the_four_tools_with_no_configuration_at_all() {
    let config = Config::new("kw-schema");
    let mut session = config.session("");
    let methods = session.dispatch("rpc.discover", json!({})).unwrap();
    let entry = methods["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "user.send")
        .unwrap()
        .clone();
    let schema = entry["params"].to_string();
    for name in ["zellij", "tmux", "kitty", "wezterm"] {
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

#[test]
fn a_pane_given_as_a_number_is_the_same_pane_as_its_text() {
    let config = Config::new("number");
    let mut session = config.session("");
    session
        .dispatch("user.send_pane", json!({"tool": "wezterm", "pane": 7}))
        .unwrap();
    assert_eq!(
        session
            .dispatch("user.send_pane", json!({"tool": "wezterm"}))
            .unwrap(),
        json!({"tool": "wezterm", "pane": "7"})
    );
}

// ext 3, send-panes-zellij: `user.send_panes`, the refusals that need no
// program. The list itself is `crates/pathlamp/tests/send_panes.rs`'s.

/// A session over `text` whose environment, as the send commands read
/// it, holds `vars` and nothing else.
fn session_with_env(config: &Config, text: &str, vars: &[(&str, &str)]) -> Session {
    let mut session = config.session(text);
    let vars: Vec<(String, std::ffi::OsString)> = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).into()))
        .collect();
    session
        .state_mut::<SendEnv>()
        .expect("the send environment slot")
        .install(Box::new(move |name| {
            vars.iter()
                .find(|(n, _)| n == name)
                .map(|(_, value)| value.clone())
        }));
    session
}

#[test]
fn user_send_panes_outside_a_multiplexer_and_without_tool_is_1001_naming_zellij_and_no_job() {
    let config = Config::new("nolist");
    let mut session = session_with_env(&config, "", &[]);
    let error = session
        .dispatch("user.send_panes", json!({}))
        .expect_err("no multiplexer");
    assert_eq!((error.code(), error.kind()), (1001, "send.no_pane_list"));
    assert!(
        format!("{:?}", error.data("tools")).contains("zellij")
            || error.to_string().contains("zellij"),
        "{error}"
    );
    no_jobs(&mut session);
}

#[test]
fn user_send_panes_for_kitty_or_wezterm_is_1001_send_no_pane_list_and_no_job() {
    let config = Config::new("cannot");
    let mut session = session_with_env(&config, "", &[("ZELLIJ", "0"), ("ZELLIJ_PANE_ID", "3")]);
    for tool in ["kitty", "wezterm"] {
        assert_eq!(
            error_kind(&mut session, "user.send_panes", json!({"tool": tool})),
            (1001, "send.no_pane_list".to_owned()),
            "{tool}"
        );
    }
    no_jobs(&mut session);
}

#[test]
fn user_send_panes_is_listed_once_and_a_declaration_replaces_it_until_removed() {
    let config = Config::new("panes-declared");
    let mut session = config.session("[commands.send_panes]\nrun = \"true\"\n");
    assert_eq!(session.config_issues(), []);
    assert_eq!(discovered(&mut session, "user.send_panes"), 1);
    let handle = session.dispatch("user.send_panes", json!({})).unwrap();
    assert_eq!(handle["state"], "running", "{handle}");

    config.write("");
    session.dispatch("config.reload", json!({})).unwrap();
    assert_eq!(discovered(&mut session, "user.send_panes"), 1);
    assert_eq!(
        error_kind(&mut session, "user.send_panes", json!({"tool": "kitty"})),
        (1001, "send.no_pane_list".to_owned())
    );
}
