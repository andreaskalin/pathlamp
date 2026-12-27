//! The `status` of a send (ext 3): a job whose calls all succeeded says
//! where the text went, and one that failed does not.
//!
//! All four tools are stubs. Each test runs again in a process of its
//! own whose environment is made from nothing, with the stubs'
//! directory as the whole of `PATH`: no multiplexer or terminal of the
//! machine can be reached, and no variable of one is seen.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{SendEnv, Session};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_SEND_RESULT";

const TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `body`, the test `name`, in a process of its own with nothing
/// in its environment but what is set here.
fn isolated(name: &str, body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-send-result-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(dir.join("bin")).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env_clear()
        .env(SCRATCH, &dir)
        .env("HOME", &dir)
        .env("PATH", dir.join("bin"))
        .env("KITTY_LISTEN_ON", "unix:/nowhere")
        .current_dir(&dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{stderr}"
    );
}

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    /// A stub `bin/<name>` running `body`.
    fn stub(&self, name: &str, body: &str) {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Makes the stub `zellij` list `terminal_2` running `command`; its
    /// other calls run `otherwise`.
    fn zellij(&self, command: &str, otherwise: &str) {
        let list = self.dir.join("panes.json");
        let panes = json!([{
            "id": 2, "is_plugin": false, "exited": false, "title": "t",
            "tab_name": "agents", "pane_command": command, "pane_cwd": "/",
        }]);
        fs::write(&list, panes.to_string()).unwrap();
        self.stub(
            "zellij",
            &format!(
                "if [ \"$2\" = list-panes ]; then /bin/cat '{}'; exit 0; fi\n{otherwise}",
                list.display()
            ),
        );
    }

    /// Makes the stub `tmux` list `%3` running `claude`, and resolve
    /// every target to `%3`.
    fn tmux(&self) {
        self.stub(
            "tmux",
            "if [ \"$1\" = display-message ]; then echo '%3'; exit 0; fi\n\
             if [ \"$1\" = list-panes ]; then\n\
             m=${4%%'#'*}\n\
             printf '%s\\n' \"$m%3${m}0${m}claude${m}/${m}title${m}0${m}\"\n\
             fi\n\
             exit 0",
        );
    }

    fn session(&self) -> Session {
        let file = self.dir.join("config.toml");
        fs::write(&file, "").unwrap();
        let mut session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(file),
                ..ConfigSpec::default()
            }),
        );
        session
            .state_mut::<SendEnv>()
            .unwrap()
            .install(Box::new(|name| std::env::var_os(name)));
        session
    }
}

/// The result of the job `method` starts.
fn result(session: &mut Session, method: &str, params: Value) -> Value {
    let handle = session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(TIMEOUT))
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn send(session: &mut Session, tool: &str, pane: &str) -> Value {
    result(
        session,
        &format!("user.send_{tool}"),
        json!({"text": "hi", "pane": pane}),
    )
}

#[test]
fn a_zellij_send_says_the_pane_that_was_checked_and_its_command() {
    isolated(
        "a_zellij_send_says_the_pane_that_was_checked_and_its_command",
        |scratch| {
            scratch.zellij("claude --resume", "exit 0");
            let mut session = scratch.session();
            // The bare number: the status names the pane's id.
            assert_eq!(
                send(&mut session, "zellij", "2"),
                json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false,
                    "status": "sent to terminal_2 (claude --resume)"})
            );
        },
    );
}

#[test]
fn a_send_to_the_paired_pane_says_where_too() {
    isolated("a_send_to_the_paired_pane_says_where_too", |scratch| {
        scratch.zellij("claude", "exit 0");
        let mut session = scratch.session();
        result(
            &mut session,
            "user.send_pane",
            json!({"tool": "zellij", "pane": "2"}),
        );
        let sent = result(&mut session, "user.send_zellij", json!({"text": "hi"}));
        assert_eq!(sent["status"], "sent to terminal_2 (claude)", "{sent}");
    });
}

#[test]
fn a_tmux_send_says_the_id_its_target_was_resolved_to() {
    isolated(
        "a_tmux_send_says_the_id_its_target_was_resolved_to",
        |scratch| {
            scratch.tmux();
            let mut session = scratch.session();
            let sent = send(&mut session, "tmux", "main.0");
            assert_eq!(sent["status"], "sent to %3 (claude)", "{sent}");
        },
    );
}

#[test]
fn a_kitty_and_a_wezterm_send_say_the_pane() {
    isolated("a_kitty_and_a_wezterm_send_say_the_pane", |scratch| {
        scratch.stub("kitten", "exit 0");
        scratch.stub("wezterm", "exit 0");
        let mut session = scratch.session();
        let sent = send(&mut session, "kitty", "id:7");
        assert_eq!(sent["status"], "sent to id:7", "{sent}");
        let sent = send(&mut session, "wezterm", "4");
        assert_eq!(sent["status"], "sent to 4", "{sent}");
    });
}

#[test]
fn a_send_whose_tool_failed_has_no_status() {
    isolated("a_send_whose_tool_failed_has_no_status", |scratch| {
        scratch.zellij("claude", "exit 1");
        scratch.stub("wezterm", "exit 2");
        let mut session = scratch.session();
        for (tool, exit) in [("zellij", 1), ("wezterm", 2)] {
            let sent = send(&mut session, tool, "2");
            assert_eq!(sent["exit"], exit, "{sent}");
            assert_eq!(sent.get("status"), None, "{sent}");
        }
        // The pane list itself fails: nothing was sent.
        scratch.stub("zellij", "exit 3");
        let sent = send(&mut session, "zellij", "2");
        assert_eq!(sent["exit"], 3, "{sent}");
        assert_eq!(sent.get("status"), None, "{sent}");
    });
}

#[test]
fn what_the_status_says_of_a_pane_is_safe_on_one_line_and_cut_after_the_id() {
    isolated(
        "what_the_status_says_of_a_pane_is_safe_on_one_line_and_cut_after_the_id",
        |scratch| {
            let long = format!("claude \u{1b}]0;x\u{7}\n\u{202e}{}", "a".repeat(200));
            scratch.zellij(&long, "exit 0");
            scratch.stub("kitten", "exit 0");
            let mut session = scratch.session();
            let status = |sent: Value| sent["status"].as_str().unwrap().to_owned();
            let safe = |text: &str| !text.chars().any(|c| c.is_control() || c == '\u{202e}');

            let zellij = status(send(&mut session, "zellij", "2"));
            assert!(
                zellij.starts_with("sent to terminal_2 (claude ^[]0;x^G"),
                "{zellij:?}"
            );
            assert!(zellij.ends_with("…)"), "{zellij:?}");
            assert!(zellij.chars().count() < 100, "{zellij:?}");
            assert!(safe(&zellij), "{zellij:?}");

            let pane = format!("title:\u{202e}{}", "b".repeat(200));
            let kitty = status(send(&mut session, "kitty", &pane));
            assert!(kitty.starts_with("sent to title:"), "{kitty:?}");
            assert!(kitty.ends_with('…'), "{kitty:?}");
            assert!(kitty.chars().count() < 100, "{kitty:?}");
            assert!(safe(&kitty), "{kitty:?}");
        },
    );
}
