//! `user.send` as a black box (ext 3, send-ui): `pathlamp ctl` against a
//! real `serve --headless` with a selection made by `sel.set`, whose
//! `PATH` starts with a private `bin` holding stubs named `zellij` and
//! `tmux`. No real multiplexer runs here; each stub records its
//! arguments and its input, one directory per call, in the order the
//! calls came. The stub `zellij` answers its pane list (made before a
//! pairing and before each send since send-panes-zellij) with
//! `panes.json`, ten shell panes, the stub `tmux` (since send-panes-tmux)
//! with `tmux-panes`, ten shell panes `%0` to `%9`, and
//! [`Scratch::seen`] leaves the list calls out.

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

const SESSION: &str = "su1";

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

/// One call a stub saw: the program's name, then its arguments, and
/// what it read on its input.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    argv: Vec<String>,
    input: String,
}

/// A private directory holding the runtime directory (`run`), the
/// configuration (`config`), the stubs (`bin`), what they saw
/// (`calls`) and a working directory (`work`); removed on drop.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-sui-", "/run/pathlamp/su1.sock");
        for sub in ["run", "config", "bin", "calls", "work"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("panes.json"), common::zellij_ten_panes()).unwrap();
        common::write_tmux_panes(&dir.path().join("tmux-panes"), &common::tmux_ten_panes());
        Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// A stub `bin/<name>` that records its call in `calls/<n>`, then
    /// runs `extra` (which may exit). A `zellij` answers its pane list
    /// with `panes.json`, a `tmux` with `tmux-panes`, before `extra`.
    fn stub(&self, name: &str, extra: &str) {
        let path = self.path("bin").join(name);
        let calls = self.path("calls");
        let list = match name {
            "zellij" => common::zellij_list_answer(&self.path("panes.json")),
            "tmux" => common::tmux_list_answer(&self.path("tmux-panes")),
            _ => String::new(),
        };
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n\
                 d='{calls}'\n\
                 n=$(( $(ls \"$d\" | wc -l) ))\n\
                 mkdir \"$d/$n.tmp\"\n\
                 for a in '{name}' \"$@\"; do printf '%s\\0' \"$a\"; done > \"$d/$n.tmp/args\"\n\
                 cat > \"$d/$n.tmp/input\"\n\
                 mv \"$d/$n.tmp\" \"$d/$n\"\n\
                 {list}\n\
                 {extra}\n\
                 exit 0\n",
                calls = calls.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The calls the stubs saw so far, in order, but zellij's and
    /// tmux's pane lists.
    fn seen(&self) -> Vec<Seen> {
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
            .map(|(_, dir)| Seen {
                argv: fs::read_to_string(dir.join("args"))
                    .unwrap()
                    .split_terminator('\0')
                    .map(str::to_owned)
                    .collect(),
                input: fs::read_to_string(dir.join("input")).unwrap(),
            })
            .filter(|seen| !common::is_zellij_list(&seen.argv) && !common::is_tmux_list(&seen.argv))
            .collect()
    }

    /// The calls once there are `n` of them.
    fn seen_n(&self, n: usize) -> Vec<Seen> {
        until(&format!("{n} calls"), || {
            let seen = self.seen();
            (seen.len() >= n).then_some(seen)
        })
    }

    fn clear_seen(&self) {
        fs::remove_dir_all(self.path("calls")).unwrap();
        fs::create_dir(self.path("calls")).unwrap();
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
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("TMUX")
            .env_remove("ZELLIJ")
            .env_remove("ZELLIJ_SESSION_NAME")
            .env_remove("ZELLIJ_PANE_ID")
            .current_dir(self.path("work"));
        command
    }

    /// `pathlamp ctl --session s1 ARGS`.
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

    /// The jobs a send started (opening a document starts others).
    /// `user.send_pane`: the pane `tool` sends go to in this running
    /// viewer, once set (for zellij, setting it is a job).
    fn pane(&self, tool: &str, pane: &str) {
        self.call(&[
            "user.send_pane",
            &format!("tool={tool}"),
            &format!("pane={pane}"),
            "--wait",
        ]);
    }

    fn jobs(&self) -> Value {
        let jobs: Vec<Value> = self.call(&["job.list"])["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| {
                let command = job["command"].as_str().unwrap();
                command.starts_with("user.send")
                    && !matches!(command, "user.send_pane" | "user.send_panes")
            })
            .cloned()
            .collect();
        Value::Array(jobs)
    }
}

/// A running `serve --headless` reading `config/config.toml`, with
/// `bin` first on its `PATH`; on drop its running jobs are cancelled (a
/// job leads its own process group, so killing the server does not end
/// the stub a send started), then it is killed.
struct Server {
    child: Child,
    scratch: PathBuf,
}

impl Server {
    fn start(scratch: &Scratch) -> Server {
        Server::start_on(
            scratch,
            &format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
        )
    }

    fn start_on(scratch: &Scratch, path: &str) -> Server {
        Server::spawn(scratch, path, &["--size", "80x24"])
    }

    fn spawn(scratch: &Scratch, path: &str, size: &[&str]) -> Server {
        let config = scratch.path("config").join("config.toml");
        if !config.exists() {
            scratch.config("");
        }
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .pathlamp(&["serve", "--headless", "--session", SESSION], path)
            .args(size)
            .env("PATHLAMP_CONFIG", &config)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server {
            child,
            scratch: scratch.root.clone(),
        };
        let socket = scratch
            .path("run")
            .join("pathlamp")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept connections", || {
            common::assert_running(&mut server.child, &socket, &stderr);
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Server {
    /// Cancels the jobs still running, so that no stub outlives the
    /// test and writes into the scratch directory while it is removed.
    fn cancel_running_jobs(&self) {
        let ctl = |args: &[&str]| {
            let mut command = common::pathlamp();
            command
                .args(["ctl", "--session", SESSION])
                .args(args)
                .env("XDG_RUNTIME_DIR", self.scratch.join("run"))
                .env("HOME", &self.scratch)
                .env("XDG_CONFIG_HOME", self.scratch.join("config"))
                .env("PATH", "/usr/bin:/bin")
                .env_remove("PATHLAMP_SOCKET")
                .env_remove("PATHLAMP_SESSION")
                .current_dir(self.scratch.join("work"))
                .stdin(Stdio::null())
                .output()
        };
        let running = || -> Vec<String> {
            let Ok(listed) = ctl(&["job.list"]) else {
                return Vec::new();
            };
            let listed = serde_json::from_slice::<Value>(&listed.stdout).unwrap_or(Value::Null);
            listed["jobs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|job| job["state"] == "running")
                .filter_map(|job| job["job"].as_str().map(str::to_owned))
                .collect()
        };
        let give_up = Instant::now() + Duration::from_secs(5);
        let mut jobs = running();
        while !jobs.is_empty() && Instant::now() < give_up {
            for id in &jobs {
                let _ = ctl(&["job.cancel", &format!("job={id}")]);
            }
            std::thread::sleep(Duration::from_millis(10));
            jobs = running();
        }
        // A cancelled job ends its program a slice later: wait until the
        // server has no child left.
        while Instant::now() < give_up
            && Command::new("pgrep")
                .args(["-P", &self.child.id().to_string()])
                .stdout(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.cancel_running_jobs();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

/// The file the tests read: `main.rs`, four lines.
const FILE: &str = "alpha\nbeta\ngamma\ndelta\n";

/// Opens `main.rs` and selects its second and third lines; returns the
/// selected text and its first line, as `sel.get` has them.
fn select(scratch: &Scratch) -> (String, u64) {
    let file = scratch.path("work").join("main.rs");
    fs::write(&file, FILE).unwrap();
    scratch.call(&["doc.open", &format!("path={}", file.display())]);
    scratch.call(&[
        "sel.set",
        "--json",
        &json!({"range": {"start": {"offset": 6}, "end": {"offset": 17}}}).to_string(),
    ]);
    let got = scratch.call(&["sel.get"]);
    (
        got["text"].as_str().unwrap().to_owned(),
        got["range"]["start"]["line"].as_u64().unwrap(),
    )
}

/// What the shipped template `name` renders to for [`select`]'s
/// selection, with the file as `{path}`: one blank line before the
/// place, also when the selection ends in a line feed (P119).
fn rendered(name: &str, selection: &str, line: u64) -> String {
    let lead = match name {
        "refactor" => "Refactor this code:",
        "explain" => "Explain what this code does:",
        _ => "Find and fix the bug in this code:",
    };
    let selection = selection.strip_suffix('\n').unwrap_or(selection);
    format!("{lead}\n\n{selection}\n\nmain.rs:{line}")
}

/// Time for a call that should not come to come.
fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

fn assert_refused(scratch: &Scratch, args: &[&str], code: i64, kind: &str) -> Value {
    let error = scratch.refused(args);
    assert_eq!(error["code"], code, "{args:?}: {error}");
    assert_eq!(error["data"]["kind"], kind, "{args:?}: {error}");
    settle();
    assert_eq!(scratch.jobs(), json!([]), "{args:?}");
    assert_eq!(scratch.seen(), [], "{args:?}");
    error
}

// A stub the server started must not outlive the server: it writes into
// the scratch directory, and a write while the directory is being
// removed leaves the directory behind.

#[test]
fn a_stub_still_running_when_the_server_is_dropped_is_ended_with_it() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "sleep 1; mkdir \"$d/late\"");
    let server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    scratch.call(&["user.send", "target=zellij", "template=refactor"]);
    scratch.seen_n(1);
    drop(server);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        !scratch.path("calls").join("late").exists(),
        "the stub outlived the server and wrote into the scratch directory"
    );
}

// Criterion 1: the body is what the template renders.

#[test]
fn the_stub_receives_what_the_template_renders_and_the_result_names_what_was_done() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    let (selection, line) = select(&scratch);
    let result = scratch.call(&["user.send", "target=zellij", "template=refactor"]);
    let body = rendered("refactor", &selection, line);
    assert_eq!(result["target"], "zellij", "{result}");
    assert_eq!(result["template"], "refactor", "{result}");
    assert_eq!(result["bytes"], body.len(), "{result}");
    assert_eq!(result["lines"], body.lines().count(), "{result}");
    assert_eq!(result["state"], "running", "{result}");
    assert!(result["job"].is_string(), "{result}");
    assert_eq!(result["warnings"], json!([]), "{result}");
    let seen = scratch.seen_n(1);
    assert_eq!(
        seen[0].argv,
        argv(&[
            "zellij",
            "action",
            "paste",
            "--pane-id",
            "terminal_3",
            "--",
            &body
        ])
    );
}

// Criterion 2: the target named is the one called.

#[test]
fn target_tmux_invokes_tmux_and_not_zellij() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    let (selection, line) = select(&scratch);
    scratch.call(&["user.send", "target=tmux", "template=explain"]);
    let seen = scratch.seen_n(2);
    settle();
    let seen_all = scratch.seen();
    assert_eq!(seen_all.len(), 2, "{seen_all:?}");
    assert!(seen.iter().all(|call| call.argv[0] == "tmux"), "{seen:?}");
    assert_eq!(seen[0].input, rendered("explain", &selection, line));
}

// Criterion 3: no selection (no client is 1006: `crates/pathlamp-core/tests/send_ui.rs`).

#[test]
fn without_a_selection_it_is_1002_sel_none_and_no_stub_is_called() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "1");
    let file = scratch.path("work").join("main.rs");
    fs::write(&file, FILE).unwrap();
    scratch.call(&["doc.open", &format!("path={}", file.display())]);
    assert_refused(&scratch, &["user.send"], 1002, "sel.none");
}

// Criterion 4: defaults and unknown names.

#[test]
fn one_target_is_used_without_naming_it() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "2");
    let (selection, line) = select(&scratch);
    let result = scratch.call(&["user.send", "template=explain"]);
    assert_eq!(result["target"], "zellij", "{result}");
    let seen = scratch.seen_n(1);
    assert_eq!(
        seen[0].argv.last().unwrap(),
        &rendered("explain", &selection, line)
    );
}

#[test]
fn two_targets_and_none_used_is_1004_naming_both() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    let error = assert_refused(&scratch, &["user.send"], 1004, "send.no_target");
    assert_eq!(
        error["data"]["targets"],
        json!(["tmux", "zellij"]),
        "{error}"
    );
}

#[test]
fn an_unknown_target_or_template_is_1001_listing_the_names_there_are() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    let error = assert_refused(
        &scratch,
        &["user.send", "target=nowhere"],
        1001,
        "send.unknown_target",
    );
    assert_eq!(
        error["data"]["targets"],
        json!(["kitty", "tmux", "wezterm", "zellij"]),
        "{error}"
    );
    let error = assert_refused(
        &scratch,
        &["user.send", "target=tmux", "template=nothing"],
        1001,
        "send.unknown_template",
    );
    assert_eq!(
        error["data"]["templates"],
        json!(["explain", "fix", "refactor"]),
        "{error}"
    );
}

// Criterion 5: the last used, and warnings.

#[test]
fn a_send_remembers_target_and_template_for_the_next_one() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    let (selection, line) = select(&scratch);
    scratch.call(&["user.send", "target=tmux", "template=fix"]);
    scratch.seen_n(2);
    scratch.clear_seen();
    let result = scratch.call(&["user.send"]);
    assert_eq!(result["target"], "tmux", "{result}");
    assert_eq!(result["template"], "fix", "{result}");
    let seen = scratch.seen_n(2);
    assert_eq!(seen[0].argv[0], "tmux");
    assert_eq!(seen[0].input, rendered("fix", &selection, line));
}

#[test]
fn an_unknown_placeholder_renders_as_written_and_is_a_warning() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.config("[send.zellij]\n[send.templates.odd]\ntext = \"X {bogus} {language}\"\n");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "2");
    select(&scratch);
    let result = scratch.call(&["user.send", "template=odd"]);
    assert_eq!(result["warnings"], json!(["bogus"]), "{result}");
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv.last().unwrap(), "X {bogus} rust");
}

// Criterion 6: dry.

#[test]
fn dry_returns_the_body_a_send_delivers_and_starts_and_remembers_nothing() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    let dry = scratch.call(&["user.send", "dry=true", "target=zellij", "template=explain"]);
    settle();
    assert_eq!(scratch.seen(), [], "a dry run calls no stub");
    assert_eq!(scratch.jobs(), json!([]));
    assert!(dry.get("job").is_none(), "{dry}");
    assert_eq!(dry["target"], "zellij", "{dry}");
    assert_eq!(dry["template"], "explain", "{dry}");
    let text = dry["text"].as_str().unwrap().to_owned();
    assert_eq!(dry["bytes"], text.len(), "{dry}");
    assert_eq!(dry["lines"], text.lines().count(), "{dry}");
    // Nothing was remembered: with two targets, no parameters is 1004.
    assert_refused(&scratch, &["user.send"], 1004, "send.no_target");
    // The same send, real, delivers exactly `text`.
    scratch.call(&["user.send", "target=zellij", "template=explain"]);
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv.last().unwrap(), &text);
}

#[test]
fn a_dry_run_does_not_change_what_the_next_send_uses() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    scratch.call(&["user.send", "target=tmux", "template=fix"]);
    scratch.seen_n(2);
    scratch.clear_seen();
    scratch.call(&["user.send", "dry=true", "target=zellij", "template=explain"]);
    let result = scratch.call(&["user.send"]);
    assert_eq!(result["target"], "tmux", "{result}");
    assert_eq!(result["template"], "fix", "{result}");
    scratch.seen_n(2);
}

// Criterion 7: made safe by the adapter, only there.

#[test]
fn an_escape_in_a_template_arrives_as_caret_bracket_and_dry_says_the_same() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.config("[send.zellij]\n[send.templates.esc]\ntext = \"a\\u001b[201~b\"\n");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "2");
    select(&scratch);
    let dry = scratch.call(&["user.send", "dry=true", "template=esc"]);
    assert_eq!(dry["text"], "a^[[201~b", "{dry}");
    scratch.call(&["user.send", "template=esc"]);
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv.last().unwrap(), "a^[[201~b");
}

// ext 3, send-adapters-kitty-wezterm: the other two targets.

#[test]
fn target_kitty_and_target_wezterm_reach_their_own_stubs() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.stub("wezterm", "");
    scratch.config("[send.kitty]\nto = \"unix:/nonexistent/kitty\"\n[send.wezterm]\n");
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");
    let (selection, line) = select(&scratch);
    let result = scratch.call(&["user.send", "target=kitty", "template=explain"]);
    assert_eq!(result["target"], "kitty", "{result}");
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv[..2], argv(&["kitten", "@"]), "{seen:?}");
    assert_eq!(seen[0].input, rendered("explain", &selection, line));

    scratch.clear_seen();
    scratch.call(&["user.send", "target=wezterm", "template=explain"]);
    let seen = scratch.seen_n(1);
    assert_eq!(
        seen[0].argv,
        argv(&["wezterm", "cli", "send-text", "--pane-id", "7"]),
        "{seen:?}"
    );
    assert_eq!(seen[0].input, rendered("explain", &selection, line));
}

// ext 3, send-pane: which tool and which pane a `user.send` uses.

#[test]
fn with_no_pane_set_user_send_target_zellij_is_1004_naming_user_send_pane_and_the_stub_sees_nothing()
 {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    select(&scratch);
    for args in [&["user.send", "target=zellij"][..], &["user.send"][..]] {
        let error = assert_refused(&scratch, args, 1004, "send.no_target");
        assert!(
            error["message"].to_string().contains("user.send_pane"),
            "{error}"
        );
    }
}

#[test]
fn a_pane_given_to_user_send_is_for_that_send_only() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    scratch.call(&["user.send", "target=zellij", "pane=terminal_5"]);
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_5");
    scratch.clear_seen();
    scratch.call(&["user.send"]);
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_3");
    let error = scratch.refused(&["user.send", "pane=-x"]);
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "send.invalid_pane", "{error}");
    assert_eq!(scratch.seen().len(), 1, "{:?}", scratch.seen());
}

#[test]
fn with_two_tools_panes_set_the_last_send_decides_the_next() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    select(&scratch);
    let error = assert_refused(&scratch, &["user.send"], 1004, "send.no_target");
    assert_eq!(
        error["data"]["targets"],
        json!(["tmux", "zellij"]),
        "{error}"
    );
    scratch.call(&["user.send", "target=tmux"]);
    scratch.seen_n(2);
    scratch.clear_seen();
    let result = scratch.call(&["user.send"]);
    assert_eq!(result["target"], "tmux", "{result}");
}
