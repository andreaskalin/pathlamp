//! The panes of the viewer's tmux session as a black box (ext 3,
//! send-panes-tmux): `user.send_panes tool=tmux`, the pairing that
//! checks the pane (`user.send_pane tool=tmux`), a `-t` target resolved
//! to its id, and the check before each send to tmux. `pathlamp ctl`
//! talks to a real `serve --headless` whose `PATH` starts with a stub
//! `tmux` that records every call, one directory per call in the order
//! they came, answers `list-panes ... -F FORMAT` by filling in the
//! format's `#{name}` fields for each pane under `tmux-panes`
//! (`common::tmux_list_answer`), and answers `display-message` with the
//! file `display`. The viewer runs "inside" tmux: `TMUX` is set and its
//! own pane, `TMUX_PANE`, is `%1`. No real tmux runs here; that is
//! `mux_smoke.rs`'s.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use common::TmuxPane;
use pathlamp_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

const SESSION: &str = "st1";

/// The viewer's own pane, as `TMUX_PANE` gives it.
const OWN: &str = "%1";

/// The document `user.send_panes` opens.
const DOC: &str = "results:user.send_panes";

/// What the stub answers to `display-message` unless a test says
/// otherwise: the id of the `claude` pane.
const RESOLVED: &str = "%3";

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

/// Time for a call that should not come to come.
fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

/// One call the stub saw: its arguments, the program first, and what it
/// read on its input.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    argv: Vec<String>,
    input: String,
}

/// A private directory: the runtime directory (`run`), the
/// configuration (`config`), the stub (`bin`), what it saw (`calls`),
/// the panes it lists (`tmux-panes`), its answer to `display-message`
/// (`display`), the viewer's working directory and root (`work`, with
/// `work/sub`) and a directory outside it (`elsewhere`). It is also the
/// viewer's home. Removed on drop.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-spt-", "/run/pathlamp/st1.sock");
        for sub in ["run", "config", "bin", "calls", "work/sub", "elsewhere"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        let scratch = Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        scratch.config("");
        scratch.panes(&four(&scratch));
        scratch.display(&format!("{RESOLVED}\n"));
        scratch.tmux("");
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// The path of `name` as a string, for a pane's directory.
    fn dir(&self, name: &str) -> String {
        self.path(name).display().to_string()
    }

    /// A stub `bin/tmux` that records its call in `calls/<n>`, then runs
    /// `first` (which may exit), then answers `list-panes` with the
    /// panes under `tmux-panes` and `display-message` with `display`;
    /// any other call exits 0.
    fn tmux(&self, first: &str) {
        let path = self.path("bin").join("tmux");
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n\
                 d='{calls}'\n\
                 n=$(( $(ls \"$d\" | wc -l) ))\n\
                 mkdir \"$d/$n.tmp\"\n\
                 for a in tmux \"$@\"; do printf '%s\\0' \"$a\"; done > \"$d/$n.tmp/args\"\n\
                 cat > \"$d/$n.tmp/input\"\n\
                 mv \"$d/$n.tmp\" \"$d/$n\"\n\
                 {first}\n\
                 {list}\n\
                 if [ \"$1\" = display-message ]; then cat '{display}'; exit 0; fi\n\
                 exit 0\n",
                calls = self.path("calls").display(),
                list = self.list_answer(),
                display = self.path("display").display(),
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The lines that answer `list-panes` with the panes under
    /// `tmux-panes`, and exit.
    fn list_answer(&self) -> String {
        common::tmux_list_answer(&self.path("tmux-panes"))
    }

    /// Makes `panes` what the stub lists.
    fn panes(&self, panes: &[TmuxPane]) {
        common::write_tmux_panes(&self.path("tmux-panes"), panes);
    }

    /// Makes `answer` what the stub prints for `display-message`.
    fn display(&self, answer: &str) {
        fs::write(self.path("display"), answer).unwrap();
    }

    /// Every call the stub saw so far, the list calls too, in order.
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
            .collect()
    }

    /// The arguments of every call the stub saw so far.
    fn seen_argv(&self) -> Vec<Vec<String>> {
        self.seen().into_iter().map(|seen| seen.argv).collect()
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
            .env_remove("TMUX_PANE")
            .env_remove("ZELLIJ")
            .env_remove("ZELLIJ_SESSION_NAME")
            .env_remove("ZELLIJ_PANE_ID")
            .env_remove("KITTY_LISTEN_ON")
            .current_dir(self.path("work"));
        command
    }

    /// The value of `TMUX` for a viewer inside the stub's tmux.
    fn tmux_env(&self) -> String {
        format!("{},4242,0", self.dir("tmux.sock"))
    }

    /// `pathlamp ctl --session st1 ARGS`.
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

/// A recorded list of four panes: a shell in the root, the viewer's
/// own, a dead pane that ran `claude` under the root, and a `claude`
/// elsewhere.
fn four(scratch: &Scratch) -> Vec<TmuxPane> {
    let mut dead = TmuxPane::new("%4", "claude", &scratch.dir("work/sub"), "✳ Done", "agents");
    dead.dead = true;
    vec![
        TmuxPane::new("%0", "bash", &scratch.dir("work"), "bash", "0"),
        TmuxPane::new(OWN, "pathlamp", &scratch.dir("work"), "pathlamp", "0"),
        dead,
        TmuxPane::new(
            "%3",
            "claude",
            &scratch.dir("elsewhere"),
            "✳ Orchestrator",
            "agents",
        ),
    ]
}

fn ids(panes: &Value) -> Vec<String> {
    panes
        .as_array()
        .unwrap_or_else(|| panic!("no panes: {panes}"))
        .iter()
        .map(|pane| pane["id"].as_str().unwrap().to_owned())
        .collect()
}

/// Whether `argv` is tmux's pane list of the viewer's own session, one
/// `-F` format holding the fields.
fn is_list(argv: &[String]) -> bool {
    argv.len() == 5
        && argv[..4] == ["tmux", "list-panes", "-s", "-F"]
        && argv[4].contains("#{pane_id}")
}

fn assert_lists(seen: &[Vec<String>]) {
    assert!(
        seen.len() == 1 && is_list(&seen[0]),
        "not one list call: {seen:?}"
    );
}

/// A running `serve --headless` with `bin` first on its `PATH`, in
/// `work`, with `env` set; killed on drop.
struct Server(Child);

impl Server {
    /// A viewer inside tmux: `TMUX` set, its own pane [`OWN`].
    fn start(scratch: &Scratch) -> Server {
        Server::start_with(
            scratch,
            &[("TMUX", &scratch.tmux_env()), ("TMUX_PANE", OWN)],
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

// Criteria 3 and 4: the list, against a recorded list of four panes.

#[test]
fn user_send_panes_tool_tmux_is_a_job_that_runs_list_panes_of_the_own_session_once() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let handle = scratch.call(&["user.send_panes", "tool=tmux"]);
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("no job handle: {handle}"))
        .to_owned();
    scratch.call(&["job.wait", &format!("job={job}")]);
    settle();
    assert_lists(&scratch.seen_argv());
}

#[test]
fn two_list_calls_give_tmux_two_formats_with_different_markers() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.call(&["user.send_panes", "tool=tmux", "--wait"]);
    scratch.call(&["user.send_panes", "tool=tmux", "--wait"]);
    settle();
    let seen = scratch.seen_argv();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(seen.iter().all(|argv| is_list(argv)), "{seen:?}");
    assert_ne!(seen[0][4], seen[1][4], "the same marker twice");
}

#[test]
fn the_claude_pane_comes_first_then_the_shell_and_not_the_dead_pane_or_the_viewer_s_own() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "tool=tmux", "--wait"]);
    assert_eq!(result["path"], DOC, "{result}");
    assert_eq!(result["kind"], "results", "{result}");
    assert_eq!(ids(&result["panes"]), ["%3", "%0"]);
    let first = &result["panes"][0];
    assert_eq!(first["command"], "claude", "{first}");
    assert_eq!(first["title"], "✳ Orchestrator", "{first}");
    assert_eq!(first["tab"], "agents", "{first}");
    assert_eq!(first["directory"], scratch.dir("elsewhere"), "{first}");
    for pane in result["panes"].as_array().unwrap() {
        assert_eq!(pane["paired"], false, "{pane}");
    }

    let lines = scratch.lines();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(
        lines[0].contains("user.send_pane tool=tmux pane="),
        "{lines:?}"
    );
    for (line, id) in lines[1..].iter().zip(["%3", "%0"]) {
        let rest = line.strip_prefix(id);
        assert!(
            rest.is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit())),
            "{line:?} does not start with {id}"
        );
    }
    assert!(lines[1].contains("✳ Orchestrator"), "{lines:?}");
    assert!(lines[2].contains("bash"), "{lines:?}");
    assert!(lines[1].contains("elsewhere"), "{lines:?}");
    let home = scratch.root.display().to_string();
    assert!(
        !lines.iter().any(|line| line.contains(&home)),
        "{home} in {lines:?}"
    );
}

#[test]
fn a_directory_holding_a_tab_a_line_break_and_another_id_is_one_row_of_its_own_pane() {
    let scratch = Scratch::new();
    scratch.panes(&[
        TmuxPane::new("%5", "bash", "/srv/a\tb\n%9", "x\n%9", "w\n%9"),
        TmuxPane::new("%6", "bash", "/srv", "y", "w"),
    ]);
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "tool=tmux", "--wait"]);
    assert_eq!(ids(&result["panes"]), ["%5", "%6"]);
    let lines = scratch.lines();
    assert_eq!(lines.len(), 3, "{lines:?}");
}

// Criterion 7: a title is a label, made safe and never sorted by.

#[test]
fn an_escape_in_a_title_is_shown_as_visible_characters_and_a_claude_title_on_bash_is_a_shell() {
    let scratch = Scratch::new();
    scratch.panes(&[
        TmuxPane::new("%5", "bash", &scratch.dir("elsewhere"), "claude", "0"),
        TmuxPane::new(
            "%6",
            "claude",
            &scratch.dir("elsewhere"),
            "\u{1b}]0;x\u{7}claude",
            "0",
        ),
    ]);
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "tool=tmux", "--wait"]);
    assert_eq!(ids(&result["panes"]), ["%6", "%5"]);
    assert_eq!(result["panes"][0]["title"], "^[]0;x^Gclaude", "{result}");
    let lines = scratch.lines();
    assert!(lines[1].contains("^[]0;x^Gclaude"), "{lines:?}");
    let all = lines.join("\n");
    assert!(!all.contains(['\u{1b}', '\u{7}']), "{all:?}");
}

// Defaults: which tool lists.

#[test]
fn inside_tmux_and_not_zellij_the_list_is_tmux_s() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.send_panes", "--wait"]);
    assert_eq!(ids(&result["panes"]), ["%3", "%0"]);
    settle();
    assert_lists(&scratch.seen_argv());
}

#[test]
fn inside_tmux_and_zellij_both_it_is_1001_naming_both_and_starts_nothing() {
    let scratch = Scratch::new();
    let _server = Server::start_with(
        &scratch,
        &[
            ("TMUX", &scratch.tmux_env()),
            ("TMUX_PANE", OWN),
            ("ZELLIJ", "0"),
            ("ZELLIJ_PANE_ID", "3"),
        ],
    );
    let error = scratch.refused(&["user.send_panes", "--wait"]);
    assert_error(&error, 1001, "send.no_pane_list");
    let data = error["data"].to_string();
    assert!(data.contains("zellij") && data.contains("tmux"), "{error}");
    settle();
    assert_eq!(scratch.seen(), []);
}

#[test]
fn outside_both_it_is_1001_naming_tmux_and_zellij_as_the_tools_that_can_list() {
    let scratch = Scratch::new();
    let _server = Server::start_with(&scratch, &[]);
    let error = scratch.refused(&["user.send_panes", "--wait"]);
    assert_error(&error, 1001, "send.no_pane_list");
    let data = error["data"].to_string();
    assert!(data.contains("zellij") && data.contains("tmux"), "{error}");
    settle();
    assert_eq!(scratch.seen(), []);
}

#[test]
fn tool_tmux_lists_outside_tmux_too() {
    let scratch = Scratch::new();
    let _server = Server::start_with(&scratch, &[("TMUX_PANE", OWN)]);
    let result = scratch.call(&["user.send_panes", "tool=tmux", "--wait"]);
    assert_eq!(ids(&result["panes"]), ["%3", "%0"]);
}

// Command exposure: `pathlamp run`.

#[test]
fn pathlamp_run_user_send_panes_tool_tmux_gives_the_same_panes() {
    let scratch = Scratch::new();
    let output = scratch
        .pathlamp(
            &["run", "user.send_panes", "tool=tmux", "--wait"],
            &format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
        )
        .env("TMUX_PANE", OWN)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(ids(&result["panes"]), ["%3", "%0"]);
    assert_lists(&scratch.seen_argv());
}

// Criterion 5: pairing with a tmux pane is a job that checks the pane.

/// The `-t` target of another form than `%N` the tests resolve.
const TARGET: &str = "work:1.2";

impl Scratch {
    /// Pairs with the tmux pane `pane` and returns the pairing job's
    /// result.
    fn pair(&self, pane: &str) -> Value {
        self.call(&[
            "user.send_pane",
            "tool=tmux",
            &format!("pane={pane}"),
            "--wait",
        ])
    }

    /// The tmux pane set in this viewer, or null.
    fn paired(&self) -> Value {
        self.call(&["user.send_pane", "tool=tmux"])["pane"].clone()
    }
}

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

/// The call that resolves `target` to its id.
fn display(target: &str) -> Vec<String> {
    argv(&["tmux", "display-message", "-p", "-t", target, "#{pane_id}"])
}

#[test]
fn pairing_with_a_listed_pane_is_a_job_that_lists_once_and_records_its_command() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let handle = scratch.call(&["user.send_pane", "tool=tmux", "pane=%3"]);
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("no job handle: {handle}"))
        .to_owned();
    let result = scratch.call(&["job.wait", &format!("job={job}")]);
    assert_eq!(result["tool"], "tmux", "{result}");
    assert_eq!(result["pane"], "%3", "{result}");
    assert_eq!(result["command"], "claude", "{result}");
    assert_eq!(result["directory"], scratch.dir("elsewhere"), "{result}");
    settle();
    assert_lists(&scratch.seen_argv());
    assert_eq!(scratch.paired(), "%3");
}

#[test]
fn a_pane_not_listed_or_dead_is_1004_send_pane_gone_and_the_pane_set_stays() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    for pane in ["%9", "%4"] {
        let error = scratch.refused(&[
            "user.send_pane",
            "tool=tmux",
            &format!("pane={pane}"),
            "--wait",
        ]);
        assert_error(&error, 1004, "send.pane_gone");
        assert_eq!(scratch.paired(), Value::Null, "{pane}");
    }
    scratch.pair("%3");
    let error = scratch.refused(&["user.send_pane", "tool=tmux", "pane=%9", "--wait"]);
    assert_error(&error, 1004, "send.pane_gone");
    assert_eq!(scratch.paired(), "%3");
}

#[test]
fn the_viewer_s_own_pane_is_1001_send_own_pane_and_the_pane_set_stays() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let error = scratch.refused(&["user.send_pane", "tool=tmux", "pane=%1", "--wait"]);
    assert_error(&error, 1001, "send.own_pane");
    assert_eq!(scratch.paired(), Value::Null);
    scratch.pair("%3");
    let error = scratch.refused(&["user.send_pane", "tool=tmux", "pane=%1", "--wait"]);
    assert_error(&error, 1001, "send.own_pane");
    assert_eq!(scratch.paired(), "%3");
}

#[test]
fn a_target_of_another_form_is_resolved_by_display_message_and_its_id_is_paired() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.pair(TARGET);
    assert_eq!(result["tool"], "tmux", "{result}");
    assert_eq!(result["pane"], RESOLVED, "{result}");
    assert_eq!(result["command"], "claude", "{result}");
    settle();
    let seen = scratch.seen_argv();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[0], display(TARGET));
    assert!(is_list(&seen[1]), "{seen:?}");
    assert_eq!(scratch.paired(), RESOLVED);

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
    assert_eq!(paired, [("%3".to_owned(), true), ("%0".to_owned(), false)]);
}

#[test]
fn a_target_that_resolves_to_no_listed_pane_or_to_no_id_is_refused_and_nothing_is_set() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    for answer in ["%9\n", "%4\n", "", "oops\n", "%3 %0\n"] {
        scratch.display(answer);
        let output = scratch.ctl(&[
            "user.send_pane",
            "tool=tmux",
            &format!("pane={TARGET}"),
            "--wait",
        ]);
        assert_eq!(output.status.code(), Some(1), "{answer:?}: {output:?}");
        assert_eq!(scratch.paired(), Value::Null, "{answer:?}");
    }
    scratch.display(&format!("{OWN}\n"));
    let error = scratch.refused(&[
        "user.send_pane",
        "tool=tmux",
        &format!("pane={TARGET}"),
        "--wait",
    ]);
    assert_error(&error, 1001, "send.own_pane");
    assert_eq!(scratch.paired(), Value::Null);
}

// Criterion 6: the check before each send to the paired pane.

impl Scratch {
    fn clear_seen(&self) {
        fs::remove_dir_all(self.path("calls")).unwrap();
        fs::create_dir(self.path("calls")).unwrap();
    }

    /// The calls that load or paste a buffer, or send a key: what puts
    /// text into a pane.
    fn pasted(&self) -> Vec<Vec<String>> {
        self.seen_argv()
            .into_iter()
            .filter(|argv| {
                matches!(
                    argv.get(1).map(String::as_str),
                    Some("load-buffer" | "paste-buffer" | "send-keys" | "set-buffer")
                )
            })
            .collect()
    }
}

/// [`four`] with the pane `id` changed by `change`, or left out when
/// `change` returns false.
fn four_with(scratch: &Scratch, id: &str, change: impl Fn(&mut TmuxPane) -> bool) -> Vec<TmuxPane> {
    four(scratch)
        .into_iter()
        .filter_map(|mut pane| {
            if pane.id == id && !change(&mut pane) {
                return None;
            }
            Some(pane)
        })
        .collect()
}

/// The `-b` value of a tmux call.
fn buffer_of(argv: &[String]) -> String {
    let at = argv
        .iter()
        .position(|a| a == "-b")
        .unwrap_or_else(|| panic!("no -b in {argv:?}"));
    argv[at + 1].clone()
}

/// Checks that `seen` is the list, then the load of `body` into a
/// buffer, then its paste into `pane`.
fn assert_sent(seen: &[Seen], pane: &str, body: &str) {
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert!(is_list(&seen[0].argv), "{seen:?}");
    let name = buffer_of(&seen[1].argv);
    assert_eq!(
        seen[1..],
        [
            Seen {
                argv: argv(&["tmux", "load-buffer", "-b", &name, "-"]),
                input: body.to_owned(),
            },
            Seen {
                argv: argv(&["tmux", "paste-buffer", "-p", "-d", "-b", &name, "-t", pane]),
                input: String::new(),
            },
        ]
    );
}

#[test]
fn a_send_after_pairing_lists_then_loads_the_buffer_then_pastes_it_into_the_pane() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    scratch.clear_seen();
    let result = scratch.call(&["user.send_tmux", "text=hi", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_sent(&scratch.seen(), "%3", "hi");
}

#[test]
fn a_paired_pane_no_longer_listed_or_dead_is_1004_send_pane_gone_and_nothing_is_loaded() {
    let scratch = Scratch::new();
    scratch.config("[send.tmux]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    for panes in [
        four_with(&scratch, "%3", |_| false),
        four_with(&scratch, "%3", |pane| {
            pane.dead = true;
            true
        }),
    ] {
        scratch.panes(&panes);
        scratch.clear_seen();
        let error = scratch.refused(&["user.send_tmux", "text=hi", "--wait"]);
        assert_error(&error, 1004, "send.pane_gone");
        settle();
        assert_lists(&scratch.seen_argv());
    }
}

#[test]
fn a_paired_pane_running_another_command_is_1004_send_pane_changed_and_nothing_is_loaded() {
    let scratch = Scratch::new();
    scratch.config("[send.tmux]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    scratch.panes(&four_with(&scratch, "%3", |pane| {
        pane.command = "bash".to_owned();
        true
    }));
    scratch.clear_seen();
    let error = scratch.refused(&["user.send_tmux", "text=hi", "--wait"]);
    assert_error(&error, 1004, "send.pane_changed");
    let data = error["data"].to_string();
    assert!(data.contains("claude"), "{error}");
    assert!(data.contains("bash"), "{error}");
    settle();
    assert_lists(&scratch.seen_argv());

    // The pairing stays; the same pane, as it was, is sent to again.
    scratch.panes(&four(&scratch));
    scratch.clear_seen();
    let result = scratch.call(&["user.send_tmux", "text=hi", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    let pasted = scratch.pasted();
    assert_eq!(pasted.len(), 3, "{pasted:?}");
    assert_eq!(pasted[1][1], "paste-buffer", "{pasted:?}");
    assert_eq!(pasted[2], argv(&["tmux", "send-keys", "-t", "%3", "Enter"]));
}

// A send with its own `pane` gets the first check only; a target of
// another form is resolved first, and the paste goes to its id.

#[test]
fn a_send_with_its_own_pane_is_checked_listed_and_sent_whatever_its_command() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    scratch.clear_seen();
    let result = scratch.call(&["user.send_tmux", "text=hi", "pane=%0", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_sent(&scratch.seen(), "%0", "hi");

    for pane in ["%9", "%4", OWN] {
        scratch.clear_seen();
        let error = scratch.refused(&[
            "user.send_tmux",
            "text=hi",
            &format!("pane={pane}"),
            "--wait",
        ]);
        assert_error(&error, 1004, "send.pane_gone");
        settle();
        assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new(), "{pane}");
    }
}

#[test]
fn a_send_to_a_target_of_another_form_resolves_it_checks_its_id_and_pastes_to_the_id() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.call(&[
        "user.send_tmux",
        "text=hi",
        &format!("pane={TARGET}"),
        "--wait",
    ]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    let seen = scratch.seen();
    assert!(!seen.is_empty(), "no call");
    assert_eq!(seen[0].argv, display(TARGET), "{seen:?}");
    assert_sent(&seen[1..], RESOLVED, "hi");

    for answer in ["%9\n", "%4\n", "", "oops\n", &format!("{OWN}\n")] {
        scratch.display(answer);
        scratch.clear_seen();
        let output = scratch.ctl(&[
            "user.send_tmux",
            "text=hi",
            &format!("pane={TARGET}"),
            "--wait",
        ]);
        assert_eq!(output.status.code(), Some(1), "{answer:?}: {output:?}");
        settle();
        assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new(), "{answer:?}");
    }
}

// A list that fails or cannot be read ends the list, the pairing and a
// send, and nothing is pasted.

/// The broken lists: what the stub does first, and the error that must
/// come of it; `None` is the tool's own exit, 1.
fn broken_lists(scratch: &Scratch) -> Vec<(&'static str, String, Option<&'static str>)> {
    let list = scratch.list_answer();
    vec![
        (
            "exits 1",
            "if [ \"$1\" = list-panes ]; then echo 'no server running' >&2; exit 1; fi".to_owned(),
            None,
        ),
        (
            "a line after the records",
            format!("if [ \"$1\" = list-panes ]; then ( {list} ); echo '%9'; exit 0; fi"),
            Some("send.panes_unreadable"),
        ),
        (
            "over 1 MiB",
            "if [ \"$1\" = list-panes ]; then head -c 1200000 /dev/zero | tr '\\000' x; exit 0; fi"
                .to_owned(),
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

/// The commands a broken list must end.
const LISTING: [&[&str]; 4] = [
    &["user.send_panes", "tool=tmux", "--wait"],
    &["user.send_pane", "tool=tmux", "pane=%0", "--wait"],
    &["user.send_tmux", "text=hi", "--wait"],
    &["user.send_tmux", "text=hi", "pane=%0", "--wait"],
];

#[test]
fn a_list_that_fails_or_cannot_be_read_ends_the_list_the_pairing_and_a_send_and_nothing_is_pasted()
{
    for case in 0..3 {
        let scratch = Scratch::new();
        let (name, first, kind) = broken_lists(&scratch).remove(case);
        scratch.config("[send.tmux]\nsubmit = true\n");
        let _server = Server::start(&scratch);
        scratch.pair("%3");
        scratch.tmux(&first);
        scratch.clear_seen();
        for args in LISTING {
            let what = format!("{name}: {args:?}");
            assert_ended(&scratch.ctl(args), kind, &what);
            assert_eq!(scratch.paired(), "%3", "{what}");
        }
        settle();
        assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new(), "{name}");
    }
}

#[test]
fn a_record_whose_id_is_not_percent_n_makes_the_whole_list_unreadable_and_nothing_is_pasted() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    let mut panes = four(&scratch);
    panes.push(TmuxPane::new("7", "bash", "/srv", "odd", "0"));
    scratch.panes(&panes);
    scratch.clear_seen();
    for args in LISTING {
        let error = scratch.refused(args);
        assert_error(&error, 1004, "send.panes_unreadable");
        assert_eq!(scratch.paired(), "%3", "{args:?}");
    }
    settle();
    assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new());
}

// send-target-fixes, criterion 1: a resolved target rewrites only the
// target. A tmux target is any word not starting with `-`, so it can be
// one of the fixed words of a later call.

/// Targets that are fixed words of the calls after the resolve.
const FIXED_WORDS: [&str; 5] = [
    "Enter",
    "paste-buffer",
    "load-buffer",
    "send-keys",
    "list-panes",
];

#[test]
fn a_send_to_a_target_named_like_a_later_call_s_word_rewrites_only_the_target() {
    let scratch = Scratch::new();
    scratch.config("[send.tmux]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    for target in FIXED_WORDS {
        scratch.clear_seen();
        let result = scratch.call(&[
            "user.send_tmux",
            "text=hi",
            &format!("pane={target}"),
            "--wait",
        ]);
        assert_eq!(result["exit"], 0, "{target}: {result}");
        settle();
        let seen = scratch.seen();
        assert_eq!(seen.len(), 5, "{target}: {seen:?}");
        assert_eq!(seen[0].argv, display(target), "{target}: {seen:?}");
        assert!(is_list(&seen[1].argv), "{target}: {seen:?}");
        let name = buffer_of(&seen[2].argv);
        assert_eq!(
            seen[2..],
            [
                Seen {
                    argv: argv(&["tmux", "load-buffer", "-b", &name, "-"]),
                    input: "hi".to_owned(),
                },
                Seen {
                    argv: argv(&[
                        "tmux",
                        "paste-buffer",
                        "-p",
                        "-d",
                        "-b",
                        &name,
                        "-t",
                        RESOLVED
                    ]),
                    input: String::new(),
                },
                Seen {
                    argv: argv(&["tmux", "send-keys", "-t", RESOLVED, "Enter"]),
                    input: String::new(),
                },
            ],
            "{target}"
        );
    }
}

#[test]
fn pairing_with_a_target_named_like_the_list_call_s_word_lists_and_pairs_its_id() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let result = scratch.pair("list-panes");
    assert_eq!(result["pane"], RESOLVED, "{result}");
    assert_eq!(result["command"], "claude", "{result}");
    settle();
    let seen = scratch.seen_argv();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[0], display("list-panes"));
    assert!(is_list(&seen[1]), "{seen:?}");
    assert_eq!(scratch.paired(), RESOLVED);
}

// send-target-fixes, criterion 2: of two pairings of the same tool in
// flight, the one started last is the one set, whatever order their
// jobs end in.

/// The target the first pairing resolves; the stub's answer for it
/// waits for the file `go`.
const SLOW: &str = "slow";

impl Scratch {
    /// A stub whose `display-message -t slow` answers `%3` only once
    /// the file `go` exists (or after about 20 seconds, so a broken run
    /// ends).
    fn tmux_slow(&self) {
        self.tmux(&format!(
            "if [ \"$1\" = display-message ] && [ \"$4\" = {SLOW} ]; then \
               i=0; \
               while [ ! -e '{go}' ] && [ $i -lt 2000 ]; do sleep 0.01; i=$((i+1)); done; \
               echo '%3'; exit 0; \
             fi",
            go = self.path("go").display(),
        ));
    }

    /// Starts `user.send_pane tool=tmux pane=PANE` and returns its job.
    fn start_pairing(&self, pane: &str) -> String {
        let handle = self.call(&["user.send_pane", "tool=tmux", &format!("pane={pane}")]);
        handle["job"]
            .as_str()
            .unwrap_or_else(|| panic!("no job handle: {handle}"))
            .to_owned()
    }
}

#[test]
fn of_two_pairings_in_flight_the_one_started_last_is_set_though_the_first_ends_last() {
    let scratch = Scratch::new();
    scratch.tmux_slow();
    let _server = Server::start(&scratch);

    let first = scratch.start_pairing(SLOW);
    until("the first pairing's resolve call", || {
        (scratch.seen_argv().first() == Some(&display(SLOW))).then_some(())
    });
    let second = scratch.start_pairing("%0");
    let result = scratch.call(&["job.wait", &format!("job={second}")]);
    assert_eq!(result["pane"], "%0", "{result}");
    assert_eq!(scratch.paired(), "%0");

    fs::write(scratch.path("go"), "").unwrap();
    let ended = scratch.ctl(&["job.wait", &format!("job={first}")]);
    assert!(ended.status.code().is_some(), "{ended:?}");
    settle();
    assert_eq!(
        scratch.paired(),
        "%0",
        "the older pairing ended last and won"
    );

    // The command recorded is the second pane's: a send to it is not
    // refused as a pane that changed, and goes to it.
    scratch.clear_seen();
    let result = scratch.call(&["user.send_tmux", "text=hi", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    settle();
    assert_sent(&scratch.seen(), "%0", "hi");
}

// ext-3-mutants, pathlamp-core: what a caller notices of the error for
// a list that cannot be read, of two tools paired at once, and of a
// program that is gone before the last call of a send.

#[test]
fn a_tmux_list_that_is_not_the_one_asked_for_says_so_and_a_list_over_the_limit_says_how_big() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let cases = broken_lists(&scratch);
    let (_, first, _) = &cases[1];
    scratch.tmux(first);
    let error = scratch.refused(&["user.send_panes", "tool=tmux", "--wait"]);
    assert_error(&error, 1004, "send.panes_unreadable");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("the pane list is not the one tmux was asked for"),
        "{error}"
    );
    assert!(!message.contains("JSON"), "{error}");

    let (_, first, _) = &cases[2];
    scratch.tmux(first);
    let error = scratch.refused(&["user.send_panes", "tool=tmux", "--wait"]);
    assert_error(&error, 1004, "send.panes_unreadable");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("the pane list is over"), "{error}");
    assert!(!message.contains("tmux was asked for"), "{error}");
}

/// A stub `zellij` in the scratch's `bin` that lists `terminal_0` to
/// `terminal_9`, each a shell, and records nothing.
fn zellij_stub(scratch: &Scratch) {
    let panes = scratch.path("zellij-panes.json");
    fs::write(&panes, common::zellij_ten_panes()).unwrap();
    let path = scratch.path("bin").join("zellij");
    fs::write(
        &path,
        format!(
            "#!/bin/sh\n{}\nexit 0\n",
            common::zellij_list_answer(&panes)
        ),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn pairing_zellij_keeps_the_command_recorded_for_tmux() {
    let scratch = Scratch::new();
    zellij_stub(&scratch);
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    let result = scratch.call(&["user.send_pane", "tool=zellij", "pane=terminal_0", "--wait"]);
    assert_eq!(result["pane"], "terminal_0", "{result}");
    assert_eq!(scratch.paired(), "%3");

    // The pane tmux was paired with now runs another command: the
    // send is refused, which it only is while its command is kept.
    scratch.panes(&four_with(&scratch, "%3", |pane| {
        pane.command = "bash".to_owned();
        true
    }));
    scratch.clear_seen();
    let error = scratch.refused(&["user.send_tmux", "text=hi", "--wait"]);
    assert_error(&error, 1004, "send.pane_changed");
    settle();
    assert_eq!(scratch.pasted(), Vec::<Vec<String>>::new());
}

/// What the stub does first when it is called as `tmux SUBCOMMAND`:
/// removes itself, so the next call of the send cannot start, and
/// fails when `fail`.
fn gone_at(subcommand: &str, fail: bool) -> String {
    let exit = if fail { " exit 1;" } else { "" };
    format!("if [ \"$1\" = {subcommand} ]; then rm -f \"$0\";{exit} fi")
}

#[test]
fn a_send_whose_cleanup_call_cannot_start_ends_with_the_failure_that_called_for_it() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    // The paste fails and tmux is gone: the buffer's delete-buffer,
    // which runs after a failure, cannot start, and the send's result
    // is the paste's failure, not a missing program.
    scratch.tmux(&gone_at("paste-buffer", true));
    scratch.clear_seen();
    let result = scratch.call(&["user.send_tmux", "text=hi", "--wait"]);
    assert_eq!(result["exit"], 1, "{result}");
    settle();
    let seen = scratch.seen_argv();
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert_eq!(seen[2][1], "paste-buffer", "{seen:?}");
}

#[test]
fn a_send_whose_next_call_cannot_start_is_1004_program_missing() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    scratch.pair("%3");
    // tmux is gone after the load: the paste cannot start, and the
    // send is no success.
    scratch.tmux(&gone_at("load-buffer", false));
    scratch.clear_seen();
    let error = scratch.refused(&["user.send_tmux", "text=hi", "--wait"]);
    assert_error(&error, 1004, "user.program_missing");
    settle();
    let seen = scratch.seen_argv();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[1][1], "load-buffer", "{seen:?}");
}

// The list that is picked from (send-picks-the-pane): `open=false`.

#[test]
fn open_false_gives_the_tmux_panes_alone_and_opens_no_document() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let doc = scratch.path("doc.md");
    fs::write(&doc, "# One\n").unwrap();
    scratch.call(&["doc.open", &format!("path={}", doc.display())]);
    let listed = scratch.call(&["user.send_panes", "--wait"]);
    scratch.call(&["nav.back"]);
    let history = scratch.call(&["nav.history"]);
    let current = scratch.call(&["doc.info"]);

    let result = scratch.call(&["user.send_panes", "open=false", "--wait"]);
    let keys: Vec<&String> = result.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["panes"], "{result}");
    assert_eq!(result["panes"], listed["panes"]);
    assert_eq!(scratch.call(&["nav.history"]), history);
    assert_eq!(scratch.call(&["doc.info"]), current);
}
