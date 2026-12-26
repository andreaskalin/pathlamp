//! The panes of the viewer's zellij session as a black box (ext 3,
//! send-panes-zellij): `user.send_panes`, the pairing that checks the
//! pane (`user.send_pane tool=zellij`), and the check before each send
//! to zellij. `pathlamp ctl` talks to a real `serve --headless` whose
//! `PATH` starts with a stub `zellij` that records every call, one
//! directory per call in the order they came, and answers `action
//! list-panes` with `panes.json`, a list in the shape zellij 0.45.1
//! prints. The viewer runs "inside" zellij: `ZELLIJ` is set and its own
//! pane, `ZELLIJ_PANE_ID`, is 3. No real zellij runs here; that is
//! `mux_smoke.rs`'s.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const SESSION: &str = "sp1";

/// The viewer's own pane, as `ZELLIJ_PANE_ID` gives it.
const OWN: &str = "3";

/// The list call, as the stub sees it.
const LIST: [&str; 5] = ["zellij", "action", "list-panes", "--json", "--all"];

/// The document `user.send_panes` opens.
const DOC: &str = "results:user.send_panes";

/// The command of the pane paired in most tests, `terminal_2`.
const ORCHESTRATOR: &str = "/usr/local/bin/claude --resume";

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

/// Time for a call that should not come to come.
fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

/// A private directory: the runtime directory (`run`), the
/// configuration (`config`), the stub (`bin`), what it saw (`calls`),
/// the list it answers (`panes.json`), the viewer's working directory
/// and root (`work`, with `work/sub`) and a directory outside it
/// (`elsewhere`). It is also the viewer's home. Removed on drop.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-spz-", "/run/pathlamp/sp1.sock");
        for sub in ["run", "config", "bin", "calls", "work/sub", "elsewhere"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        let scratch = Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        scratch.config("");
        scratch.panes(&five(&scratch));
        scratch.zellij(&format!(
            "cat '{}'; exit 0",
            scratch.path("panes.json").display()
        ));
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// The path of `name` as a string, for a list's `pane_cwd`.
    fn dir(&self, name: &str) -> String {
        self.path(name).display().to_string()
    }

    /// A stub `bin/zellij` that records its call in `calls/<n>`, then,
    /// called as `zellij action list-panes ...`, runs `on_list`; any
    /// other call exits 0.
    fn zellij(&self, on_list: &str) {
        let path = self.path("bin").join("zellij");
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n\
                 d='{calls}'\n\
                 n=$(( $(ls \"$d\" | wc -l) ))\n\
                 mkdir \"$d/$n.tmp\"\n\
                 for a in zellij \"$@\"; do printf '%s\\0' \"$a\"; done > \"$d/$n.tmp/args\"\n\
                 mv \"$d/$n.tmp\" \"$d/$n\"\n\
                 if [ \"$1\" = action ] && [ \"$2\" = list-panes ]; then\n\
                 {on_list}\n\
                 fi\n\
                 exit 0\n",
                calls = self.path("calls").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Makes `list` what the stub answers to its pane list.
    fn panes(&self, list: &Value) {
        fs::write(self.path("panes.json"), list.to_string()).unwrap();
    }

    /// Every call the stub saw so far, the list calls too, in order.
    fn seen(&self) -> Vec<Vec<String>> {
        let mut numbered: Vec<(usize, PathBuf)> = fs::read_dir(self.path("calls"))
            .unwrap()
            .filter_map(|entry| {
                let entry = entry.unwrap();
                let n = entry.file_name().to_str()?.parse().ok()?;
                Some((n, entry.path()))
            })
            .collect();
        numbered.sort();
        numbered
            .into_iter()
            .map(|(_, dir)| {
                fs::read_to_string(dir.join("args"))
                    .unwrap()
                    .split_terminator('\0')
                    .map(str::to_owned)
                    .collect()
            })
            .collect()
    }

    fn config(&self, text: &str) {
        fs::write(self.path("config").join("config.toml"), text).unwrap();
    }

    fn pathlamp(&self, args: &[&str], path: &str) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("PATH", path)
            .env("PATHLAMP_CONFIG", self.path("config").join("config.toml"))
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("TMUX")
            .env_remove("ZELLIJ")
            .env_remove("ZELLIJ_SESSION_NAME")
            .env_remove("ZELLIJ_PANE_ID")
            .env_remove("KITTY_LISTEN_ON")
            .current_dir(self.path("work"));
        command
    }

    /// `pathlamp ctl --session sp1 ARGS`.
    fn ctl(&self, args: &[&str]) -> Output {
        self.pathlamp(&["ctl", "--session", SESSION], "/usr/bin:/bin")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// Like [`ctl`](Scratch::ctl); it must succeed.
    fn call(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            text(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// Like [`ctl`](Scratch::ctl); it must fail, and its error is
    /// returned.
    fn refused(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{args:?}: {}",
            text(&output.stdout)
        );
        serde_json::from_slice(&output.stderr)
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {}", text(&output.stderr)))
    }

    /// The lines of the `results` document `user.send_panes` opened.
    fn lines(&self) -> Vec<String> {
        self.call(&["doc.text", &format!("path={DOC}")])["text"]
            .as_str()
            .unwrap()
            .split('\n')
            .map(str::to_owned)
            .collect()
    }
}

/// A terminal pane as zellij 0.45.1 lists it, without its geometry.
fn entry(id: u64, command: &str, cwd: &str, title: &str, tab: &str) -> Value {
    json!({
        "id": id,
        "is_plugin": false,
        "is_focused": false,
        "is_floating": false,
        "title": title,
        "exited": false,
        "exit_status": null,
        "is_held": false,
        "terminal_command": command,
        "plugin_url": null,
        "tab_id": 0,
        "tab_position": 0,
        "tab_name": tab,
        "pane_command": command,
        "pane_cwd": cwd,
    })
}

/// A recorded `list-panes --json --all` of five panes: a plugin (whose
/// id 2 is also a terminal pane's), a shell in the root, a `claude`
/// elsewhere, the viewer's own pane, and a `claude` under the root.
fn five(scratch: &Scratch) -> Value {
    json!([
        {
            "id": 2, "is_plugin": true, "is_focused": false, "title": "tab-bar",
            "exited": false, "exit_status": null, "terminal_command": null,
            "plugin_url": "tab-bar", "tab_id": 0, "tab_position": 0, "tab_name": "Tab #1",
        },
        entry(0, "/bin/bash", &scratch.dir("work"), "bash", "Tab #1"),
        entry(4, "claude", &scratch.dir("elsewhere"), "✳ Review", "agents"),
        entry(3, "pathlamp", &scratch.dir("work"), "pathlamp", "Tab #1"),
        entry(2, ORCHESTRATOR, &scratch.dir("work/sub"), "✳ Orchestrator", "agents"),
    ])
}

fn ids(panes: &Value) -> Vec<String> {
    panes
        .as_array()
        .unwrap_or_else(|| panic!("no panes: {panes}"))
        .iter()
        .map(|pane| pane["id"].as_str().unwrap().to_owned())
        .collect()
}

/// A running `serve --headless` with `bin` first on its `PATH`, in
/// `work`, with `env` set; killed on drop.
struct Server(Child);

impl Server {
    /// A viewer inside zellij: `ZELLIJ` set, its own pane [`OWN`].
    fn start(scratch: &Scratch) -> Server {
        Server::start_with(
            scratch,
            &[
                ("ZELLIJ", "0"),
                ("ZELLIJ_SESSION_NAME", "sp"),
                ("ZELLIJ_PANE_ID", OWN),
            ],
        )
    }

    fn start_with(scratch: &Scratch, env: &[(&str, &str)]) -> Server {
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .pathlamp(
                &[
                    "serve",
                    "--headless",
                    "--session",
                    SESSION,
                    "--size",
                    "80x24",
                ],
                &format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
            )
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("pathlamp")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept connections", || {
            common::assert_running(&mut server.0, &socket, &stderr);
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn assert_error(error: &Value, code: i64, kind: &str) {
    assert_eq!(error["code"], code, "{error}");
    assert_eq!(error["data"]["kind"], kind, "{error}");
}

// Criterion 3: the list, against a recorded list of five panes.

#[test]
fn user_send_panes_is_a_job_that_runs_the_list_call_once() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let handle = scratch.call(&["user.send_panes"]);
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("no job handle: {handle}"))
        .to_owned();
    scratch.call(&["job.wait", &format!("job={job}")]);
    settle();
    assert_eq!(scratch.seen(), [argv(&LIST)]);
}

#[test]
fn the_two_claude_panes_come_first_then_the_shell_and_not_the_plugin_or_the_viewer_s_own() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "--wait"]);
    assert_eq!(result["path"], DOC, "{result}");
    assert_eq!(result["kind"], "results", "{result}");
    assert_eq!(
        ids(&result["panes"]),
        ["terminal_2", "terminal_4", "terminal_0"]
    );
    let first = &result["panes"][0];
    assert_eq!(first["command"], ORCHESTRATOR, "{first}");
    assert_eq!(first["title"], "✳ Orchestrator", "{first}");
    assert_eq!(first["tab"], "agents", "{first}");
    assert!(
        first["directory"].as_str().unwrap().ends_with("sub"),
        "{first}"
    );
    for pane in result["panes"].as_array().unwrap() {
        assert_eq!(pane["paired"], false, "{pane}");
    }

    let lines = scratch.lines();
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(
        lines[0].contains("user.send_pane tool=zellij pane="),
        "{lines:?}"
    );
    for (line, id) in lines[1..]
        .iter()
        .zip(["terminal_2", "terminal_4", "terminal_0"])
    {
        assert!(line.starts_with(id), "{line:?} does not start with {id}");
    }
    assert!(lines[1].contains("claude"), "{lines:?}");
    assert!(lines[1].contains("✳ Orchestrator"), "{lines:?}");
    assert!(lines[3].contains("/bin/bash"), "{lines:?}");
    // The directory under the home directory is shown relative to it.
    assert!(lines[2].contains("elsewhere"), "{lines:?}");
    let home = scratch.root.display().to_string();
    assert!(
        !lines.iter().any(|line| line.contains(&home)),
        "{home} in {lines:?}"
    );
}

// Criterion 4: a title is a label, made safe and never sorted by.

#[test]
fn an_escape_in_a_title_is_shown_as_visible_characters_and_a_claude_title_on_a_shell_is_a_shell() {
    let scratch = Scratch::new();
    scratch.panes(&json!([
        entry(1, "/bin/bash", &scratch.dir("elsewhere"), "claude", "t"),
        entry(
            5,
            "claude",
            &scratch.dir("elsewhere"),
            "\u{1b}]0;x\u{7}claude",
            "t"
        ),
    ]));
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "--wait"]);
    assert_eq!(ids(&result["panes"]), ["terminal_5", "terminal_1"]);
    assert_eq!(result["panes"][0]["title"], "^[]0;x^Gclaude", "{result}");
    let lines = scratch.lines();
    assert!(lines[1].contains("^[]0;x^Gclaude"), "{lines:?}");
    let all = lines.join("\n");
    assert!(!all.contains(['\u{1b}', '\u{7}']), "{all:?}");
}

// Criterion 9: which tool lists.

#[test]
fn with_neither_zellij_nor_tool_it_is_1001_naming_the_tools_that_can_list_and_starts_nothing() {
    let scratch = Scratch::new();
    let _server = Server::start_with(&scratch, &[]);
    let error = scratch.refused(&["user.send_panes", "--wait"]);
    assert_error(&error, 1001, "send.no_pane_list");
    assert!(error["data"].to_string().contains("zellij"), "{error}");
    settle();
    assert_eq!(scratch.seen(), Vec::<Vec<String>>::new());
}

#[test]
fn kitty_and_wezterm_cannot_list_and_are_1001_send_no_pane_list() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    for tool in ["kitty", "wezterm"] {
        let error = scratch.refused(&["user.send_panes", &format!("tool={tool}"), "--wait"]);
        assert_error(&error, 1001, "send.no_pane_list");
    }
    settle();
    assert_eq!(scratch.seen(), Vec::<Vec<String>>::new());
}

#[test]
fn tool_zellij_lists_outside_zellij_too() {
    let scratch = Scratch::new();
    let _server = Server::start_with(&scratch, &[("ZELLIJ_PANE_ID", OWN)]);
    let result = scratch.call(&["user.send_panes", "tool=zellij", "--wait"]);
    assert_eq!(
        ids(&result["panes"]),
        ["terminal_2", "terminal_4", "terminal_0"]
    );
}

// Command exposure: `pathlamp run`.

#[test]
fn pathlamp_run_user_send_panes_gives_the_same_panes() {
    let scratch = Scratch::new();
    let output = scratch
        .pathlamp(
            &["run", "user.send_panes", "tool=zellij", "--wait"],
            &format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
        )
        .env("ZELLIJ_PANE_ID", OWN)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        ids(&result["panes"]),
        ["terminal_2", "terminal_4", "terminal_0"]
    );
    assert_eq!(scratch.seen(), [argv(&LIST)]);
}

// Criterion 5: pairing with a zellij pane is a job that checks the pane.

impl Scratch {
    /// Pairs with the zellij pane `pane` and returns the pairing job's
    /// result.
    fn pair(&self, pane: &str) -> Value {
        self.call(&[
            "user.send_pane",
            "tool=zellij",
            &format!("pane={pane}"),
            "--wait",
        ])
    }

    /// The zellij pane set in this viewer, or null.
    fn paired(&self) -> Value {
        self.call(&["user.send_pane", "tool=zellij"])["pane"].clone()
    }

    fn clear_seen(&self) {
        fs::remove_dir_all(self.path("calls")).unwrap();
        fs::create_dir(self.path("calls")).unwrap();
    }
}

/// [`five`] with the terminal pane `id` changed by `change`, or left
/// out when `change` makes it null.
fn five_with(scratch: &Scratch, id: u64, change: impl Fn(&mut Value)) -> Value {
    let list = five(scratch)
        .as_array()
        .unwrap()
        .iter()
        .cloned()
        .filter_map(|mut entry| {
            if entry["id"] == id && entry["is_plugin"] == false {
                change(&mut entry);
            }
            (!entry.is_null()).then_some(entry)
        })
        .collect();
    Value::Array(list)
}

#[test]
fn pairing_with_a_zellij_pane_is_a_job_that_lists_once_and_records_the_pane_s_command() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let handle = scratch.call(&["user.send_pane", "tool=zellij", "pane=terminal_2"]);
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("no job handle: {handle}"))
        .to_owned();
    let result = scratch.call(&["job.wait", &format!("job={job}")]);
    assert_eq!(result["tool"], "zellij", "{result}");
    assert_eq!(result["pane"], "terminal_2", "{result}");
    assert_eq!(result["command"], ORCHESTRATOR, "{result}");
    assert_eq!(result["directory"], scratch.dir("work/sub"), "{result}");
    settle();
    assert_eq!(scratch.seen(), [argv(&LIST)]);
    assert_eq!(scratch.paired(), "terminal_2");
}

#[test]
fn after_pairing_user_send_panes_marks_that_row_paired() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("terminal_4");
    let result = scratch.call(&["user.send_panes", "--wait"]);
    let paired: Vec<(String, bool)> = result["panes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pane| {
            (
                pane["id"].as_str().unwrap().to_owned(),
                pane["paired"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        paired,
        [
            ("terminal_2".to_owned(), false),
            ("terminal_4".to_owned(), true),
            ("terminal_0".to_owned(), false),
        ]
    );
}

#[test]
fn a_pane_not_listed_exited_or_a_plugin_is_1004_send_pane_gone_and_the_pane_set_stays() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    for pane in ["terminal_9", "plugin_2"] {
        let error = scratch.refused(&[
            "user.send_pane",
            "tool=zellij",
            &format!("pane={pane}"),
            "--wait",
        ]);
        assert_error(&error, 1004, "send.pane_gone");
        assert_eq!(scratch.paired(), Value::Null, "{pane}");
    }
    scratch.pair("terminal_2");
    scratch.panes(&five_with(&scratch, 4, |pane| pane["exited"] = json!(true)));
    for pane in ["terminal_9", "terminal_4"] {
        let error = scratch.refused(&[
            "user.send_pane",
            "tool=zellij",
            &format!("pane={pane}"),
            "--wait",
        ]);
        assert_error(&error, 1004, "send.pane_gone");
        assert_eq!(scratch.paired(), "terminal_2", "{pane}");
    }
}

#[test]
fn the_viewer_s_own_pane_is_1001_send_own_pane_and_the_pane_set_stays() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    for pane in ["terminal_3", "3"] {
        let error = scratch.refused(&[
            "user.send_pane",
            "tool=zellij",
            &format!("pane={pane}"),
            "--wait",
        ]);
        assert_error(&error, 1001, "send.own_pane");
        assert_eq!(scratch.paired(), Value::Null, "{pane}");
    }
    scratch.pair("terminal_2");
    scratch.clear_seen();
    let error = scratch.refused(&["user.send_pane", "tool=zellij", "pane=terminal_3", "--wait"]);
    assert_error(&error, 1001, "send.own_pane");
    assert_eq!(scratch.paired(), "terminal_2");
}

#[test]
fn a_bare_number_pairs_with_the_terminal_pane_of_that_number() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.pair("2");
    assert_eq!(result["command"], ORCHESTRATOR, "{result}");
}

// Criterion 6: the check before each send to the paired pane.

impl Scratch {
    /// The calls the stub saw that were not the pane list: pastes and
    /// writes.
    fn pasted(&self) -> Vec<Vec<String>> {
        self.seen()
            .into_iter()
            .filter(|argv| !common::is_zellij_list(argv))
            .collect()
    }
}

/// The paste of `text` into `pane`, as the stub sees it.
fn paste(pane: &str, text: &str) -> Vec<String> {
    argv(&["zellij", "action", "paste", "--pane-id", pane, "--", text])
}

#[test]
fn a_send_after_pairing_makes_two_calls_the_list_then_the_paste() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("terminal_2");
    scratch.clear_seen();
    let result = scratch.call(&["user.send_zellij", "text=hi", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_eq!(scratch.seen(), [argv(&LIST), paste("terminal_2", "hi")]);
}

#[test]
fn a_paired_pane_no_longer_listed_or_exited_is_1004_send_pane_gone_and_nothing_is_pasted() {
    let scratch = Scratch::new();
    scratch.config("[send.zellij]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    scratch.pair("terminal_2");
    for list in [
        five_with(&scratch, 2, |pane| *pane = Value::Null),
        five_with(&scratch, 2, |pane| pane["exited"] = json!(true)),
    ] {
        scratch.panes(&list);
        scratch.clear_seen();
        let error = scratch.refused(&["user.send_zellij", "text=hi", "--wait"]);
        assert_error(&error, 1004, "send.pane_gone");
        settle();
        assert_eq!(scratch.seen(), [argv(&LIST)], "{list}");
    }
}

#[test]
fn a_paired_pane_running_another_command_is_1004_send_pane_changed_with_both_commands() {
    let scratch = Scratch::new();
    scratch.config("[send.zellij]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    scratch.pair("terminal_2");
    scratch.panes(&five_with(&scratch, 2, |pane| {
        pane["pane_command"] = json!("/bin/bash");
        pane["terminal_command"] = json!("/bin/bash");
    }));
    scratch.clear_seen();
    let error = scratch.refused(&["user.send_zellij", "text=hi", "--wait"]);
    assert_error(&error, 1004, "send.pane_changed");
    let data = error["data"].to_string();
    assert!(data.contains(ORCHESTRATOR), "{error}");
    assert!(data.contains("/bin/bash"), "{error}");
    settle();
    assert_eq!(scratch.seen(), [argv(&LIST)]);
    // The pairing stays; the same pane, as it was, is sent to again.
    scratch.panes(&five(&scratch));
    let result = scratch.call(&["user.send_zellij", "text=hi", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_eq!(
        scratch.pasted(),
        [
            paste("terminal_2", "hi"),
            argv(&["zellij", "action", "write", "--pane-id", "terminal_2", "13"]),
        ]
    );
}

// Criterion 7: a send with its own `pane` gets the first check only.

#[test]
fn a_send_with_its_own_pane_is_refused_when_it_is_not_listed_and_sent_whatever_its_command() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("terminal_2");
    let send = ["user.send_zellij", "text=hi", "pane=terminal_4", "--wait"];

    scratch.clear_seen();
    let result = scratch.call(&send);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_eq!(scratch.seen(), [argv(&LIST), paste("terminal_4", "hi")]);

    scratch.panes(&five_with(&scratch, 4, |pane| {
        pane["pane_command"] = json!("/usr/bin/zsh");
    }));
    scratch.clear_seen();
    let result = scratch.call(&send);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_eq!(scratch.pasted(), [paste("terminal_4", "hi")]);

    scratch.panes(&five_with(&scratch, 4, |pane| *pane = Value::Null));
    scratch.clear_seen();
    let error = scratch.refused(&send);
    assert_error(&error, 1004, "send.pane_gone");
    settle();
    assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new());
}

#[test]
fn a_send_with_its_own_pane_and_none_paired_is_checked_too_and_the_viewer_s_own_is_gone() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_zellij", "text=hi", "pane=4", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    for pane in ["terminal_3", "terminal_9", "plugin_2"] {
        scratch.clear_seen();
        let error = scratch.refused(&[
            "user.send_zellij",
            "text=hi",
            &format!("pane={pane}"),
            "--wait",
        ]);
        assert_error(&error, 1004, "send.pane_gone");
        settle();
        assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new(), "{pane}");
    }
}

// Criterion 8: a list that fails, cannot be read or does not end ends
// the command, and nothing is pasted.

/// The broken lists: what the stub does on its list call, and the
/// error that must come of it; `None` is the tool's own exit, 1.
fn broken_lists(scratch: &Scratch) -> Vec<(&'static str, String, Option<&'static str>)> {
    vec![
        ("exits 1", "echo 'no session' >&2; exit 1".to_owned(), None),
        (
            "not JSON",
            "echo 'not json'; exit 0".to_owned(),
            Some("send.panes_unreadable"),
        ),
        (
            "over 1 MiB",
            format!(
                "cat '{}'; head -c 1200000 /dev/zero | tr '\\000' ' '; exit 0",
                scratch.path("panes.json").display()
            ),
            Some("send.panes_unreadable"),
        ),
    ]
}

/// Checks that `output`, of `pathlamp ctl ... --wait`, ended with the
/// error 1004 `kind`, or, for `None`, with 1004
/// `send.panes_unreadable` or the tool's exit 1 as the job's result.
fn assert_ended(output: &Output, kind: Option<&str>, what: &str) {
    match (output.status.code(), kind) {
        (Some(1), Some(kind)) => {
            let error: Value = serde_json::from_slice(&output.stderr).unwrap();
            assert_error(&error, 1004, kind);
        }
        (Some(1), None) => {
            let error: Value = serde_json::from_slice(&output.stderr).unwrap();
            assert_error(&error, 1004, "send.panes_unreadable");
        }
        (Some(0), None) => {
            let result: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["exit"], 1, "{what}: {result}");
        }
        _ => panic!(
            "{what}: {:?} {} {}",
            output.status,
            text(&output.stdout),
            text(&output.stderr)
        ),
    }
}

#[test]
fn a_list_that_fails_or_cannot_be_read_ends_the_list_the_pairing_and_a_send_and_nothing_is_pasted()
{
    for case in 0..3 {
        let scratch = Scratch::new();
        let (name, on_list, kind) = broken_lists(&scratch).remove(case);
        scratch.config("[send.zellij]\nsubmit = true\n");
        let _server = Server::start(&scratch);
        scratch.pair("terminal_2");
        scratch.zellij(&on_list);
        scratch.clear_seen();
        for args in [
            &["user.send_panes", "--wait"][..],
            &["user.send_pane", "tool=zellij", "pane=terminal_4", "--wait"],
            &["user.send_zellij", "text=hi", "--wait"],
            &["user.send_zellij", "text=hi", "pane=terminal_4", "--wait"],
        ] {
            let what = format!("{name}: {args:?}");
            assert_ended(&scratch.ctl(args), kind, &what);
            assert_eq!(scratch.paired(), "terminal_2", "{what}");
        }
        settle();
        assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new(), "{name}");
    }
}

#[test]
fn a_list_that_does_not_end_is_ended_by_the_send_s_timeout_and_nothing_is_pasted() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("terminal_2");
    scratch.zellij("exec sleep 30");
    scratch.clear_seen();
    let begun = Instant::now();
    let error = scratch.refused(&["user.send_zellij", "text=hi", "--wait"]);
    let elapsed = begun.elapsed();
    assert_error(&error, 1005, "user.timeout");
    assert!(
        elapsed >= Duration::from_secs(9) && elapsed < Duration::from_secs(15),
        "took {elapsed:?}"
    );
    settle();
    assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new());
}

// ext-3-mutants, pathlamp-core.

#[test]
fn a_list_that_is_not_json_says_so_and_names_no_other_tool() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.zellij("echo 'not json'; exit 0");
    let error = scratch.refused(&["user.send_panes", "--wait"]);
    assert_error(&error, 1004, "send.panes_unreadable");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("the pane list is not the JSON expected"),
        "{error}"
    );
    assert!(!message.contains("tmux"), "{error}");
}

#[test]
fn an_own_pane_that_is_no_number_is_no_pane_a_send_could_be_refused_for() {
    let scratch = Scratch::new();
    // `+2` is what a number parse takes but no zellij id; the viewer's
    // own pane is then unknown, and terminal_2 is a pane like another.
    let _server = Server::start_with(
        &scratch,
        &[
            ("ZELLIJ", "0"),
            ("ZELLIJ_SESSION_NAME", "sp"),
            ("ZELLIJ_PANE_ID", "+2"),
        ],
    );
    let result = scratch.pair("2");
    assert_eq!(result["command"], ORCHESTRATOR, "{result}");
    assert_eq!(scratch.paired(), "terminal_2");
}

// The list that is picked from (send-picks-the-pane): `open=false`.

#[test]
fn open_false_gives_the_panes_alone_and_opens_no_document() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("terminal_4");
    let documents = scratch.call(&["doc.list"]);
    let history = scratch.call(&["nav.history"]);
    scratch.clear_seen();

    let result = scratch.call(&["user.send_panes", "open=false", "--wait"]);
    let keys: Vec<&String> = result.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["panes"], "{result}");
    assert_eq!(
        ids(&result["panes"]),
        ["terminal_2", "terminal_4", "terminal_0"]
    );
    assert_eq!(result["panes"][0]["command"], ORCHESTRATOR, "{result}");
    assert_eq!(result["panes"][1]["paired"], true, "{result}");
    settle();
    assert_eq!(scratch.seen(), [argv(&LIST)]);
    assert_eq!(scratch.call(&["doc.list"]), documents);
    assert_eq!(scratch.call(&["nav.history"]), history);
}

#[test]
fn open_false_leaves_the_document_of_an_earlier_list_as_it_is() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.call(&["user.send_panes", "--wait"]);
    let before = scratch.lines();
    scratch.panes(&five_with(&scratch, 4, |pane| *pane = Value::Null));
    let result = scratch.call(&["user.send_panes", "open=false", "--wait"]);
    assert_eq!(ids(&result["panes"]), ["terminal_2", "terminal_0"]);
    assert_eq!(scratch.lines(), before);
}

#[test]
fn open_false_refuses_a_list_that_cannot_be_read_as_before() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.zellij("echo 'not json'; exit 0");
    let error = scratch.refused(&["user.send_panes", "open=false", "--wait"]);
    assert_error(&error, 1004, "send.panes_unreadable");
}

// Guard: without `open` the list is still the document, and pairing is a
// pick, also with one agent.

#[test]
fn guard_without_open_the_document_opens_and_one_agent_is_not_paired_by_itself() {
    let scratch = Scratch::new();
    scratch.panes(&json!([entry(
        4,
        "claude",
        &scratch.dir("elsewhere"),
        "Review",
        "agents"
    )]));
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "--wait"]);
    assert_eq!(result["path"], DOC, "{result}");
    assert_eq!(scratch.lines().len(), 2);
    assert_eq!(scratch.paired(), Value::Null);
    settle();
    assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new());
}
