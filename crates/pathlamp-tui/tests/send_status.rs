//! What the status line says of a pairing and of a send (ext 3): the
//! pane that was paired, why a pairing or a send was refused, and, as
//! before, how a program ended.
//!
//! The commands are typed at the command prompt of a viewer on the
//! virtual client, and the loop is turned until `user.finished` has
//! been published, with no sleeps. `zellij` and `tmux` are stubs. Each
//! test runs again in a process of its own whose environment is made
//! from nothing, with the stubs' directory as the whole of `PATH`: no
//! multiplexer of the machine can be reached, and no variable of one is
//! seen. The viewer runs "inside" both: its own panes are zellij's
//! `terminal_3` and tmux's `%1`.

#![cfg(unix)]

mod no_watch;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use pathlamp_core::command::Event as Published;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_SEND_STATUS";

/// Wide enough for any message of these commands.
const WIDE: u16 = 600;

/// The command of the zellij pane most tests pair with, `terminal_2`.
const AGENT: &str = "claude --resume";

/// Runs `body`, the test `name`, in a process of its own with nothing
/// in its environment but what is set here.
fn isolated(name: &str, body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-ss-")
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
        .env("ZELLIJ", "0")
        .env("ZELLIJ_PANE_ID", "3")
        .env("TMUX", "stub")
        .env("TMUX_PANE", "%1")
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
    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// A stub `bin/<name>` running `body`.
    fn stub(&self, name: &str, body: &str) {
        let path = self.path("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Makes the stub `zellij` list `terminal_2` running `command`,
    /// titled `title`; its other calls run `otherwise`.
    fn zellij_with(&self, command: &str, title: &str, otherwise: &str) {
        let panes = json!([{
            "id": 2, "is_plugin": false, "exited": false, "title": title,
            "tab_name": "agents", "pane_command": command, "pane_cwd": "/",
        }]);
        fs::write(self.path("panes.json"), panes.to_string()).unwrap();
        self.stub(
            "zellij",
            &format!(
                "if [ \"$2\" = list-panes ]; then /bin/cat '{}'; exit 0; fi\n{otherwise}",
                self.path("panes.json").display()
            ),
        );
    }

    fn zellij(&self, command: &str) {
        self.zellij_with(command, "title", "exit 0");
    }

    /// Makes the stub `tmux` list `%3` running `command` (a `printf`
    /// format), and resolve every target to `resolved`.
    fn tmux(&self, command: &str, resolved: &str) {
        fs::write(self.path("resolved"), format!("{resolved}\n")).unwrap();
        self.stub(
            "tmux",
            &format!(
                "if [ \"$1\" = display-message ]; then /bin/cat '{}'; exit 0; fi\n\
                 if [ \"$1\" = list-panes ]; then\n\
                 m=${{4%%'#'*}}\n\
                 c=$(printf '{command}')\n\
                 printf '%s\\n' \"$m%3${{m}}0${{m}}$c${{m}}/${{m}}title${{m}}0${{m}}\"\n\
                 fi\n\
                 exit 0",
                self.path("resolved").display()
            ),
        );
    }

    /// A viewer `width` columns wide on a document, with `config` as
    /// its configuration.
    fn viewer(&self, width: u16, config: &str) -> Viewer {
        fs::write(self.path("config.toml"), config).unwrap();
        let document = self.path("doc.md");
        let text: String = (1..=20).map(|n| format!("line {n}\n\n")).collect();
        fs::write(&document, text).unwrap();
        let mut session = Session::with_config(
            &[pathlamp_tui::register],
            load(ConfigSpec {
                file: Some(self.path("config.toml")),
                ..ConfigSpec::default()
            }),
        );
        session.set_cache_dir(None);
        session
            .state_mut::<SendEnv>()
            .unwrap()
            .install(Box::new(|name| std::env::var_os(name)));
        assert_eq!(session.config_issues(), []);
        let finished = session.registry().bus().subscribe("user.finished");
        no_watch::unwatched(&mut session);
        let caps: Caps = detect(
            &|_| None,
            &Overrides {
                synchronized_output: Some(false),
                ..Overrides::default()
            },
        )
        .caps;
        let size = Size { width, height: 10 };
        let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
        view.open(document.to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
        view.view_mut().set_path(Some("story.md".to_owned()));
        view.draw().unwrap();
        Viewer { view, finished }
    }
}

struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
}

impl Viewer {
    fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params)
            .unwrap_or_else(|e| panic!("{method}: {e}"))
    }

    /// `line` typed at the command prompt and accepted.
    fn typed(&mut self, line: &str) -> Result<Value, Value> {
        self.ok("prompt.open", json!({"kind": "command"}));
        self.ok("prompt.edit", json!({"action": "insert", "text": line}));
        self.dispatch("prompt.accept", json!({}))
    }

    /// The data of the next `user.finished`.
    fn finished(&mut self) -> Value {
        loop {
            if let Ok(event) = self.finished.try_recv() {
                return event.data;
            }
            self.view.turn().unwrap();
        }
    }

    /// Types `line`, which starts a job, and waits for the job.
    fn run(&mut self, line: &str) -> Value {
        self.typed(line)
            .unwrap_or_else(|e| panic!("{line} starts a job: {e}"));
        self.finished()
    }

    /// Types `line`, whose job must be refused with `kind`, and checks
    /// that the status line shows the error's message.
    fn refused(&mut self, line: &str, kind: &str) {
        let data = self.run(line);
        assert_eq!(data["error"]["data"]["kind"], kind, "{line}: {data}");
        let message = data["error"]["message"].as_str().unwrap().to_owned();
        let row = self.status();
        assert!(row.contains(&message), "{line}: {message:?} not in {row:?}");
    }

    fn select(&mut self) {
        self.ok(
            "sel.set",
            json!({"range": {"start": {"offset": 0}, "end": {"offset": 6}}}),
        );
    }

    /// A key as the terminal delivers it, and the turn that runs it.
    fn key(&mut self, notation: &str) {
        self.view
            .sender()
            .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
            .unwrap();
        self.view.turn().unwrap();
    }

    /// The rows of the drawn screen.
    fn screen(&mut self) -> Vec<String> {
        let lines = self.ok("view.render", json!({}));
        serde_json::from_value(lines["lines"].clone()).unwrap()
    }

    /// The status line of the drawn screen.
    fn status(&mut self) -> String {
        self.screen().pop().unwrap()
    }
}

/// Whether nothing in `row` could act on a terminal.
fn is_safe(row: &str) -> bool {
    row.chars()
        .all(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

const PAIR: &str = "user.send_pane tool=zellij pane=terminal_2";

// Guards: how a program ended.

const USER_X: &str = "[commands.x]\nrun = \"x\"\n";

#[test]
fn a_user_command_that_a_signal_ended_is_told_as_one_and_only_once() {
    isolated(
        "a_user_command_that_a_signal_ended_is_told_as_one_and_only_once",
        |scratch| {
            scratch.stub("x", "kill -TERM $$");
            let mut v = scratch.viewer(WIDE, USER_X);
            v.run("user.x");
            let row = v.status();
            assert!(row.contains("user.x: ended by a signal"), "{row}");
            v.key("j");
            assert!(!v.status().contains("signal"), "{}", v.status());
            v.ok("view.info", json!({}));
            assert!(!v.status().contains("signal"), "{}", v.status());
        },
    );
}

#[test]
fn a_user_command_that_ended_with_a_status_is_told_with_it() {
    isolated(
        "a_user_command_that_ended_with_a_status_is_told_with_it",
        |scratch| {
            scratch.stub("x", "echo boom >&2; exit 3");
            let mut v = scratch.viewer(WIDE, USER_X);
            v.run("user.x");
            let row = v.status();
            assert!(row.contains("user.x: exit 3: boom"), "{row}");
        },
    );
}

#[test]
fn a_user_command_that_timed_out_is_told_so() {
    isolated("a_user_command_that_timed_out_is_told_so", |scratch| {
        scratch.stub("x", "exec /bin/sleep 30");
        let config = format!("{USER_X}mode = \"filter\"\ntimeout = \"200ms\"\n");
        let mut v = scratch.viewer(WIDE, &config);
        v.run("user.x");
        let row = v.status();
        assert!(row.contains("user.x: timed out"), "{row}");
    });
}

#[test]
fn a_user_command_that_succeeded_adds_nothing() {
    isolated("a_user_command_that_succeeded_adds_nothing", |scratch| {
        scratch.stub("x", "exit 0");
        let mut v = scratch.viewer(WIDE, USER_X);
        let before = v.status();
        v.run("user.x");
        assert_eq!(v.status(), before);
    });
}

#[test]
fn a_send_whose_tool_is_not_there_says_which() {
    isolated("a_send_whose_tool_is_not_there_says_which", |scratch| {
        let mut v = scratch.viewer(WIDE, "");
        let error = v.typed("user.send_zellij text=hi pane=2").unwrap_err();
        assert_eq!(error["data"]["kind"], "user.program_missing", "{error}");
        // The prompt stays open, with the message on a row above it.
        let screen = v.screen().join("\n");
        assert!(screen.contains("no program `zellij`"), "{screen}");
    });
}

#[test]
fn a_send_that_succeeded_is_told_with_the_pane_it_went_to() {
    isolated(
        "a_send_that_succeeded_is_told_with_the_pane_it_went_to",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            let data = v.run("user.send_zellij text=hi pane=2");
            assert_eq!(data["result"]["exit"], 0, "{data}");
            let row = v.status();
            assert!(
                row.contains(&format!("sent to terminal_2 ({AGENT})")),
                "{row}"
            );
        },
    );
}

#[test]
fn a_tmux_send_that_succeeded_is_told_with_the_pane_it_resolved_to() {
    isolated(
        "a_tmux_send_that_succeeded_is_told_with_the_pane_it_resolved_to",
        |scratch| {
            scratch.tmux("claude", "%3");
            let mut v = scratch.viewer(WIDE, "");
            v.run("user.send_tmux text=hi pane=main.0");
            let row = v.status();
            assert!(row.contains("sent to %3 (claude)"), "{row}");
        },
    );
}

#[test]
fn a_send_or_a_pairing_whose_tool_a_signal_ended_is_told_as_one() {
    isolated(
        "a_send_or_a_pairing_whose_tool_a_signal_ended_is_told_as_one",
        |scratch| {
            scratch.zellij_with(AGENT, "title", "kill -TERM $$");
            let mut v = scratch.viewer(WIDE, "");
            v.run("user.send_zellij text=hi pane=2");
            let row = v.status();
            assert!(row.contains("user.send_zellij: ended by a signal"), "{row}");
            scratch.stub("zellij", "kill -TERM $$");
            v.run(PAIR);
            let row = v.status();
            assert!(row.contains("user.send_pane: ended by a signal"), "{row}");
        },
    );
}

#[test]
fn a_pairing_whose_tool_failed_is_told_with_its_status() {
    isolated(
        "a_pairing_whose_tool_failed_is_told_with_its_status",
        |scratch| {
            scratch.stub("zellij", "echo 'no session' >&2; exit 1");
            let mut v = scratch.viewer(WIDE, "");
            v.run(PAIR);
            let row = v.status();
            assert!(row.contains("user.send_pane: exit 1: no session"), "{row}");
        },
    );
}

#[test]
fn a_refusal_that_starts_no_job_shows_its_message() {
    isolated(
        "a_refusal_that_starts_no_job_shows_its_message",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            let refusals = [
                ("user.send", "send.no_target"),
                ("user.send_zellij text=hi", "send.no_target"),
                (
                    "user.send_pane tool=zellij pane=terminal_3",
                    "send.own_pane",
                ),
                (
                    "user.send_pane tool=zellij pane=window",
                    "send.invalid_pane",
                ),
                (
                    "user.send target=zellij pane=2 template=nothing",
                    "send.unknown_template",
                ),
                ("user.send target=zellij pane=2", "sel.none"),
            ];
            for (line, kind) in refusals {
                let error = v.typed(line).unwrap_err();
                assert_eq!(error["data"]["kind"], kind, "{line}: {error}");
                let message = error["message"].as_str().unwrap().to_owned();
                // The prompt stays open, with the message on a row above it.
                let screen = v.screen().join("\n");
                assert!(
                    screen.contains(&message),
                    "{line}: {message:?} not in {screen:?}"
                );
                v.ok("prompt.abort", json!({}));
            }
        },
    );
}

#[test]
fn the_answer_of_a_pairing_to_a_client_is_the_pane_or_the_error() {
    isolated(
        "the_answer_of_a_pairing_to_a_client_is_the_pane_or_the_error",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            let handle = v.ok("user.send_pane", json!({"tool": "zellij", "pane": "2"}));
            v.finished();
            let status = v.ok("job.status", json!({"job": handle["job"]}));
            assert_eq!(
                status["result"],
                json!({"tool": "zellij", "pane": "terminal_2", "command": AGENT, "directory": "/"}),
                "{status}"
            );
            let handle = v.ok("user.send_pane", json!({"tool": "zellij", "pane": "9"}));
            v.finished();
            let status = v.ok("job.status", json!({"job": handle["job"]}));
            assert_eq!(status["state"], "error", "{status}");
            assert_eq!(status["error"]["code"], 1004, "{status}");
            assert_eq!(status["error"]["data"]["kind"], "send.pane_gone");
        },
    );
}

// A pairing that succeeded.

/// The status line after a pairing names the pane and its command.
fn says_paired(v: &mut Viewer, pane: &str, command: &str) {
    let row = v.status();
    assert!(!row.contains("signal"), "{row}");
    assert!(row.contains(pane), "{row}");
    assert!(row.contains(command), "{row}");
}

#[test]
fn a_zellij_pairing_is_told_with_the_pane_and_its_command_until_a_key() {
    isolated(
        "a_zellij_pairing_is_told_with_the_pane_and_its_command_until_a_key",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            // The bare number: the message names the id that was paired.
            v.run("user.send_pane tool=zellij pane=2");
            says_paired(&mut v, "terminal_2", AGENT);
            v.key("j");
            v.ok("view.info", json!({}));
            let row = v.status();
            assert!(!row.contains("terminal_2"), "told twice: {row}");
        },
    );
}

#[test]
fn a_tmux_pairing_is_told_with_the_pane_it_resolved_to_and_its_command() {
    isolated(
        "a_tmux_pairing_is_told_with_the_pane_it_resolved_to_and_its_command",
        |scratch| {
            scratch.tmux("claude", "%3");
            let mut v = scratch.viewer(WIDE, "");
            v.run("user.send_pane tool=tmux pane=main.0");
            says_paired(&mut v, "%3", "claude");
        },
    );
}

#[test]
fn a_narrow_status_line_keeps_the_id_of_the_paired_pane() {
    isolated(
        "a_narrow_status_line_keeps_the_id_of_the_paired_pane",
        |scratch| {
            scratch.zellij("/usr/local/lib/node_modules/bin/claude --resume --verbose");
            let mut v = scratch.viewer(60, "");
            v.run(PAIR);
            let row = v.status();
            assert!(!row.contains("signal"), "{row}");
            assert!(row.contains("terminal_2"), "{row}");
        },
    );
}

// A refused pairing.

#[test]
fn a_pairing_with_a_pane_that_is_not_there_shows_why() {
    isolated(
        "a_pairing_with_a_pane_that_is_not_there_shows_why",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            v.refused(
                "user.send_pane tool=zellij pane=terminal_99",
                "send.pane_gone",
            );
        },
    );
}

#[test]
fn a_tmux_pairing_with_a_target_that_names_no_pane_shows_why() {
    isolated(
        "a_tmux_pairing_with_a_target_that_names_no_pane_shows_why",
        |scratch| {
            scratch.tmux("claude", "");
            let mut v = scratch.viewer(WIDE, "");
            v.refused("user.send_pane tool=tmux pane=main.7", "send.pane_gone");
        },
    );
}

#[test]
fn a_tmux_pairing_with_a_target_that_is_the_viewers_own_pane_shows_why() {
    isolated(
        "a_tmux_pairing_with_a_target_that_is_the_viewers_own_pane_shows_why",
        |scratch| {
            scratch.tmux("claude", "%1");
            let mut v = scratch.viewer(WIDE, "");
            v.refused("user.send_pane tool=tmux pane=main.0", "send.own_pane");
        },
    );
}

#[test]
fn a_pairing_whose_pane_list_cannot_be_read_shows_why() {
    isolated(
        "a_pairing_whose_pane_list_cannot_be_read_shows_why",
        |scratch| {
            scratch.stub("zellij", "echo 'not a list'");
            let mut v = scratch.viewer(WIDE, "");
            v.refused(PAIR, "send.panes_unreadable");
        },
    );
}

// A refused send.

#[test]
fn a_send_of_the_selection_to_a_pane_that_has_gone_shows_why() {
    isolated(
        "a_send_of_the_selection_to_a_pane_that_has_gone_shows_why",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            v.run(PAIR);
            scratch.stub("zellij", "if [ \"$2\" = list-panes ]; then echo '[]'; fi");
            v.select();
            v.refused("user.send", "send.pane_gone");
        },
    );
}

#[test]
fn a_send_to_a_pane_that_runs_something_else_now_shows_why() {
    isolated(
        "a_send_to_a_pane_that_runs_something_else_now_shows_why",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            v.run(PAIR);
            scratch.zellij("bash");
            v.select();
            v.refused("user.send", "send.pane_changed");
        },
    );
}

#[test]
fn a_tmux_send_to_a_pane_that_runs_something_else_now_shows_why() {
    isolated(
        "a_tmux_send_to_a_pane_that_runs_something_else_now_shows_why",
        |scratch| {
            scratch.tmux("claude", "%3");
            let mut v = scratch.viewer(WIDE, "");
            v.run("user.send_pane tool=tmux pane=%3");
            scratch.tmux("bash", "%3");
            v.refused("user.send_tmux text=hi", "send.pane_changed");
        },
    );
}

/// A send never says `send.own_pane`: the viewer's own pane is left out
/// of the list, so it is one that is not there.
#[test]
fn a_send_to_the_viewers_own_pane_shows_why() {
    isolated("a_send_to_the_viewers_own_pane_shows_why", |scratch| {
        scratch.zellij(AGENT);
        let mut v = scratch.viewer(WIDE, "");
        v.refused("user.send_zellij text=hi pane=terminal_3", "send.pane_gone");
        scratch.tmux("claude", "%1");
        v.refused("user.send_tmux text=hi pane=main.0", "send.pane_gone");
    });
}

#[test]
fn a_send_whose_pane_list_cannot_be_read_shows_why() {
    isolated(
        "a_send_whose_pane_list_cannot_be_read_shows_why",
        |scratch| {
            scratch.stub("zellij", "echo 'not a list'");
            let mut v = scratch.viewer(WIDE, "");
            v.refused("user.send_zellij text=hi pane=2", "send.panes_unreadable");
        },
    );
}

// What a pane says of itself reaches the status line made safe.

/// An OSC title sequence, a carriage return, a C1 control and a bidi
/// override.
const HOSTILE: &str = "claude \u{1b}]0;owned\u{7}\r\u{9b}2J\u{202e}end";

#[test]
fn a_paired_panes_command_and_title_with_escapes_are_told_sanitised() {
    isolated(
        "a_paired_panes_command_and_title_with_escapes_are_told_sanitised",
        |scratch| {
            scratch.zellij_with(HOSTILE, HOSTILE, "exit 0");
            let mut v = scratch.viewer(WIDE, "");
            v.run(PAIR);
            let row = v.status();
            assert!(row.contains("terminal_2"), "{row:?}");
            assert!(row.contains("claude ^[]0;owned"), "{row:?}");
            assert!(is_safe(&row), "{row:?}");
        },
    );
}

#[test]
fn a_changed_panes_command_with_escapes_is_told_sanitised() {
    isolated(
        "a_changed_panes_command_with_escapes_is_told_sanitised",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            v.run(PAIR);
            scratch.zellij_with(HOSTILE, HOSTILE, "exit 0");
            v.refused("user.send_zellij text=hi", "send.pane_changed");
            let row = v.status();
            assert!(row.contains("claude ^[]0;owned"), "{row:?}");
            assert!(is_safe(&row), "{row:?}");
        },
    );
}

// The list of the panes, the step before a pairing.

#[test]
fn a_pane_list_that_succeeded_is_not_told_as_a_signal() {
    isolated(
        "a_pane_list_that_succeeded_is_not_told_as_a_signal",
        |scratch| {
            scratch.zellij(AGENT);
            let mut v = scratch.viewer(WIDE, "");
            let data = v.run("user.send_panes tool=zellij");
            assert_eq!(data["state"], "done", "{data}");
            let row = v.status();
            assert!(!row.contains("signal"), "{row}");
        },
    );
}

#[test]
fn a_pane_list_that_cannot_be_read_shows_why() {
    isolated("a_pane_list_that_cannot_be_read_shows_why", |scratch| {
        scratch.stub("zellij", "echo 'not a list'");
        let mut v = scratch.viewer(WIDE, "");
        v.refused("user.send_panes tool=zellij", "send.panes_unreadable");
    });
}
