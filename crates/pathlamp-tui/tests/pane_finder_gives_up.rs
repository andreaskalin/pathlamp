//! What the finder of panes drops when it closes or makes way with a job
//! under way: the send that is not checked yet, the list that comes
//! late, and what either would have said; and what it says when there is
//! no row to take.
//!
//! `zellij` is a stub. Each test runs again in a process of its own whose
//! environment is made from nothing, with the stub's directory as the
//! whole of `PATH`: no multiplexer of the machine can be reached.

#![cfg(unix)]

mod no_watch;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_PANE_FINDER_GIVES_UP";

const TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `body`, the test `name`, in a process of its own with nothing in
/// its environment but what is set here, on a viewer with a selection.
fn isolated(name: &str, body: impl FnOnce(Viewer)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Viewer::start(dir.into()));
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-pfg-")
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

struct Viewer {
    view: EventLoop,
    dir: PathBuf,
}

impl Viewer {
    /// The stub's list call leaves `listing`, waits while `hold_list` is
    /// there and gives `panes.json` as it was when it was called; it holds
    /// the list call after it when `hold_next` is there. Any
    /// other leaves `pasted` and waits while `hold_paste` is there.
    fn start(dir: PathBuf) -> Viewer {
        let script = format!(
            "#!/bin/sh\nPATH=/usr/bin:/bin\ncd '{}'\n\
             if [ \"$2\" = list-panes ]; then\n\
             panes=$(cat panes.json); : > listing\n\
             while [ -e hold_list ]; do sleep 0.02; done\n\
             mv hold_next hold_list 2>/dev/null\n\
             printf '%s' \"$panes\"; exit 0\nfi\n\
             : > pasted\nwhile [ -e hold_paste ]; do sleep 0.02; done\n",
            dir.display()
        );
        let stub = dir.join("bin/zellij");
        fs::write(&stub, script).unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        let document = dir.join("doc.md");
        fs::write(&document, "line one\n\nline two\n").unwrap();
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        session.set_cache_dir(None);
        session
            .state_mut::<SendEnv>()
            .unwrap()
            .install(Box::new(|name| std::env::var_os(name)));
        no_watch::unwatched(&mut session);
        let caps = detect(&|_| None, &Overrides::default()).caps;
        let size = Size {
            width: 120,
            height: 20,
        };
        let mut view = EventLoop::new(session, Client::new_virtual(caps), size);
        view.open(document.to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
        view.draw().unwrap();
        let mut viewer = Viewer { view, dir };
        viewer.panes("claude");
        viewer.ok(
            "sel.set",
            json!({"range": {"start": {"offset": 0}, "end": {"offset": 8}}}),
        );
        viewer
    }

    /// `terminal_2` runs `command`.
    fn panes(&self, command: &str) {
        let panes = json!([{"id": 2, "pane_command": command, "pane_cwd": "/srv", "title": "t"}]);
        fs::write(self.dir.join("panes.json"), panes.to_string()).unwrap();
    }

    fn make(&self, name: &str) {
        fs::write(self.dir.join(name), "").unwrap();
    }

    fn remove(&self, name: &str) {
        fs::remove_file(self.dir.join(name)).unwrap();
    }

    fn has(&self, name: &str) -> bool {
        self.dir.join(name).exists()
    }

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

    fn all(&mut self) -> String {
        let lines = self.ok("view.render", json!({}));
        let lines: Vec<String> = serde_json::from_value(lines["lines"].clone()).unwrap();
        lines.join("\n")
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Viewer) -> bool) {
        let give_up = Instant::now() + TIMEOUT;
        while !done(self) {
            assert!(Instant::now() < give_up, "no {what}:\n{}", self.all());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Turns the loop for a while, for what should not come to come.
    fn settle(&mut self) {
        let end = Instant::now() + Duration::from_millis(300);
        while Instant::now() < end {
            self.ok("view.info", json!({}));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn open(&mut self) {
        self.ok("prompt.open", json!({"kind": "panes"}));
    }

    fn open_list(&mut self) {
        self.open();
        self.until("the row", |v| v.all().contains("terminal_2  claude"));
    }

    /// Accepts the row with the list call of the send held.
    fn pick_held(&mut self) {
        self.open_list();
        self.remove("listing");
        self.make("hold_list");
        self.ok("prompt.accept", json!({}));
        self.until("the check", |v| v.has("listing"));
    }

    /// Picks a pane that has changed, and waits for its new row.
    fn pick_refused(&mut self) {
        self.open_list();
        self.panes("sh");
        self.ok("prompt.accept", json!({}));
        self.until("the new row", |v| v.all().contains("terminal_2  sh"));
    }

    /// `prompt.accept` with no row to take; returns what it says.
    fn takes_none(&mut self) -> String {
        let error = self.dispatch("prompt.accept", json!({})).unwrap_err();
        assert_eq!(error["data"]["kind"], "prompt.no_match", "{error}");
        let message = error["message"].as_str().unwrap().to_owned();
        assert!(self.all().contains(&message), "{}", self.all());
        self.settle();
        assert!(!self.has("pasted"));
        message
    }

    fn nothing_was_sent(&mut self) {
        self.settle();
        assert!(!self.has("pasted"));
        let paired = self.ok("user.send_pane", json!({"tool": "zellij"}));
        assert_eq!(paired["pane"], Value::Null);
        let all = self.all();
        assert!(!all.contains("terminal_2"), "{all}");
        assert!(!all.contains("cancelled"), "{all}");
    }
}

#[test]
fn escape_before_the_pane_is_checked_stops_the_send() {
    isolated(
        "escape_before_the_pane_is_checked_stops_the_send",
        |mut v| {
            v.pick_held();
            v.ok("prompt.abort", json!({}));
            // Also the refusal it would have come to is not told.
            v.remove("hold_list");
            v.nothing_was_sent();
        },
    );
}

#[test]
fn another_prompt_opened_before_the_pane_is_checked_stops_the_send() {
    isolated(
        "another_prompt_opened_before_the_pane_is_checked_stops_the_send",
        |mut v| {
            v.pick_held();
            v.ok("prompt.open", json!({"kind": "command"}));
            v.remove("hold_list");
            v.nothing_was_sent();
            v.ok("prompt.abort", json!({}));
        },
    );
}

#[test]
fn escape_while_the_text_is_on_its_way_closes_the_prompt_and_the_delivery_is_told() {
    isolated(
        "escape_while_the_text_is_on_its_way_closes_the_prompt_and_the_delivery_is_told",
        |mut v| {
            v.open_list();
            v.make("hold_paste");
            v.ok("prompt.accept", json!({}));
            v.until("the paste", |v| v.has("pasted"));
            v.ok("prompt.abort", json!({}));
            v.remove("hold_paste");
            v.until("the status", |v| {
                v.all().contains("sent to terminal_2 (claude)")
            });
            assert!(v.dispatch("prompt.abort", json!({})).is_err(), "closed");
        },
    );
}

#[test]
fn a_list_asked_for_before_the_prompt_was_opened_anew_is_not_taken() {
    isolated(
        "a_list_asked_for_before_the_prompt_was_opened_anew_is_not_taken",
        |mut v| {
            v.panes("vim");
            v.make("hold_list");
            v.open();
            v.until("the first list", |v| v.has("listing"));
            v.panes("claude");
            v.remove("hold_list");
            v.open();
            v.until("the row", |v| v.all().contains("terminal_2  claude"));
            v.settle();
            assert!(!v.all().contains("vim"), "{}", v.all());
        },
    );
}

#[test]
fn a_list_that_fails_after_escape_is_not_told() {
    isolated("a_list_that_fails_after_escape_is_not_told", |mut v| {
        fs::write(v.dir.join("panes.json"), "not json").unwrap();
        v.make("hold_list");
        v.open();
        v.until("the list call", |v| v.has("listing"));
        v.ok("prompt.abort", json!({}));
        v.remove("hold_list");
        v.settle();
        assert!(!v.all().contains("JSON"), "{}", v.all());
    });
}

#[test]
fn what_enter_said_while_the_list_was_read_goes_when_the_rows_come() {
    isolated(
        "what_enter_said_while_the_list_was_read_goes_when_the_rows_come",
        |mut v| {
            v.make("hold_list");
            v.open();
            let error = v.dispatch("prompt.accept", json!({})).unwrap_err();
            assert_eq!(error["data"]["kind"], "prompt.no_match", "{error}");
            assert!(v.all().contains("no pane to pick yet"), "{}", v.all());
            v.remove("hold_list");
            v.until("the row", |v| v.all().contains("terminal_2  claude"));
            assert!(!v.all().contains("to pick yet"), "{}", v.all());
        },
    );
}

#[test]
fn a_second_accept_answers_the_job_under_way() {
    isolated("a_second_accept_answers_the_job_under_way", |mut v| {
        v.open_list();
        v.make("hold_paste");
        let first = v.ok("prompt.accept", json!({}));
        assert_eq!(v.ok("prompt.accept", json!({})), first);
        v.remove("hold_paste");
        v.until("the status", |v| v.all().contains("sent to terminal_2"));
    });
}

#[test]
fn a_selection_too_long_to_send_opens_nothing() {
    isolated("a_selection_too_long_to_send_opens_nothing", |mut v| {
        let long = v.dir.join("long.md");
        fs::write(&long, "x".repeat(70_000)).unwrap();
        v.ok("doc.open", json!({"path": long}));
        v.ok(
            "sel.set",
            json!({"range": {"start": {"offset": 0}, "end": {"offset": 70_000}}}),
        );
        let error = v
            .dispatch("prompt.open", json!({"kind": "panes"}))
            .unwrap_err();
        assert_eq!(error["code"], 1003, "{error}");
        assert_eq!(error["data"]["kind"], "send.too_long", "{error}");
        assert!(v.dispatch("prompt.abort", json!({})).is_err());
        assert!(!v.has("listing"));
    });
}

#[test]
fn accept_after_a_refusal_keeps_the_reason_and_without_one_says_to_choose() {
    isolated(
        "accept_after_a_refusal_keeps_the_reason_and_without_one_says_to_choose",
        |mut v| {
            v.pick_refused();
            for _ in 0..2 {
                assert!(v.takes_none().contains("now runs `sh`"));
            }
            // A key clears the reason; the cursor's moves choose nothing.
            for key in ["left", "home", "right"] {
                let key = pathlamp_keymap::parse(key).unwrap();
                v.view.sender().send(Event::Key(key)).unwrap();
                v.view.turn().unwrap();
            }
            assert!(!v.all().contains("now runs"), "{}", v.all());
            assert!(v.takes_none().contains("choose a pane"));
        },
    );
}

#[test]
fn accept_while_the_list_is_read_again_keeps_the_reason() {
    isolated(
        "accept_while_the_list_is_read_again_keeps_the_reason",
        |mut v| {
            v.open_list();
            v.panes("sh");
            v.make("hold_next");
            v.ok("prompt.accept", json!({}));
            v.until("the refusal", |v| v.all().contains("now runs `sh`"));
            assert!(v.all().contains("listing panes"), "{}", v.all());
            assert!(v.takes_none().contains("now runs `sh`"));
            v.remove("hold_list");
            v.until("the new row", |v| v.all().contains("terminal_2  sh"));
            assert!(v.takes_none().contains("now runs `sh`"));
        },
    );
}

#[test]
fn a_row_there_is_no_room_for_is_not_taken() {
    isolated("a_row_there_is_no_room_for_is_not_taken", |mut v| {
        let resize = |v: &mut Viewer, height| {
            let size = Size { width: 120, height };
            v.view.sender().send(Event::Resize(size)).unwrap();
            v.view.turn().unwrap();
        };
        resize(&mut v, 2);
        v.open();
        v.settle();
        let error = v.dispatch("prompt.accept", json!({})).unwrap_err();
        assert_eq!(error["data"]["kind"], "prompt.no_match", "{error}");
        resize(&mut v, 20);
        assert!(v.all().contains("terminal_2  claude"), "{}", v.all());
        v.ok("prompt.accept", json!({}));
        v.until("the status", |v| v.all().contains("sent to terminal_2"));
    });
}
