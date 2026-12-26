//! User commands as a black box: `pathlamp ctl user.<name>` against a
//! real `pathlamp serve --headless` whose configuration declares them,
//! each in a private runtime and configuration directory.

#![cfg(unix)]

mod common;
#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const SESSION: &str = "u1";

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

/// A private directory holding the runtime directory (`run`), the
/// configuration (`config`), fixture programs (`bin`) and a working
/// directory (`work`); removed on drop.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-usr-", "/run/pathlamp/u1.sock");
        for sub in ["run", "config", "bin", "work"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// An executable `#!/bin/sh` program at `dir/name` running `body`.
    fn program_in(&self, dir: &str, name: &str, body: &str) -> String {
        let path = self.path(dir).join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn program(&self, name: &str, body: &str) -> String {
        self.program_in("bin", name, body)
    }

    fn config(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path("config").join(name);
        fs::write(&path, text).unwrap();
        path
    }

    /// `pathlamp ARGS` in the working directory `work`, with this
    /// runtime directory, `PATH` and environment `env` added.
    fn pathlamp(&self, args: &[&str], path: &str, env: &[(&str, &str)]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("PATH", path)
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .envs(env.iter().copied())
            .current_dir(self.path("work"));
        command
    }

    /// `pathlamp ctl --session u1 ARGS`.
    fn ctl(&self, args: &[&str]) -> Output {
        let mut command = self.pathlamp(&["ctl", "--session", SESSION], "/usr/bin:/bin", &[]);
        command.args(args).output().unwrap()
    }

    /// Like [`ctl`](Scratch::ctl), the result parsed; it must succeed.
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

    /// The names of the declared `user.*` commands `rpc.discover` lists.
    fn user_methods(&self) -> Vec<String> {
        self.call(&["rpc.discover"])["methods"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["name"].as_str())
            .filter(|n| n.starts_with("user."))
            // Shipped by pathlamp, not declared by these tests.
            .filter(|n| {
                !matches!(
                    *n,
                    "user.changes"
                        | "user.follow"
                        | "user.open_editor"
                        | "user.open_with"
                        | "user.send"
                        | "user.send_kitty"
                        | "user.send_pane"
                        | "user.send_panes"
                        | "user.send_tmux"
                        | "user.send_wezterm"
                        | "user.send_zellij"
                )
            })
            .map(str::to_owned)
            .collect()
    }

    /// Runs `method` and returns its job's result, once done.
    fn run_job(&self, method: &str) -> Value {
        let handle = self.call(&[method]);
        assert_eq!(handle["state"], "running", "{handle}");
        let job = handle["job"].as_str().unwrap().to_owned();
        self.done(&job)["result"].clone()
    }

    /// The status of job `job` once it is no longer running.
    fn done(&self, job: &str) -> Value {
        until("the job to finish", || {
            let status = self.call(&["job.status", &format!("job={job}")]);
            (status["state"] != "running").then_some(status)
        })
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A running `serve --headless` reading `config/config.toml`, killed on
/// drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        Server::start_with(scratch, "/usr/bin:/bin", &[])
    }

    fn start_with(scratch: &Scratch, path: &str, env: &[(&str, &str)]) -> Server {
        let config = scratch.path("config").join("config.toml");
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .pathlamp(
                &[
                    "serve",
                    "--headless",
                    "--session",
                    SESSION,
                    "--size",
                    "100x30",
                ],
                path,
                env,
            )
            .env("PATHLAMP_CONFIG", &config)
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

fn gated(scratch: &Scratch, gate: &Path) -> String {
    scratch.program(
        "word-count.sh",
        &format!(
            "while [ ! -e '{}' ]; do sleep 0.02; done; echo counted",
            gate.display()
        ),
    )
}

#[test]
fn a_declared_command_is_in_rpc_discover_with_a_description_naming_the_program() {
    let scratch = Scratch::new();
    let program = scratch.program("word-count.sh", "wc -w");
    scratch.config(
        "config.toml",
        &format!("[commands.word_count]\nrun = \"{program}\"\n"),
    );
    let _server = Server::start(&scratch);
    let methods = scratch.call(&["rpc.discover"])["methods"].clone();
    let method = methods
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "user.word_count")
        .expect("user.word_count is discovered")
        .clone();
    assert!(
        method["description"].as_str().unwrap().contains(&program),
        "{method}"
    );
}

#[test]
fn ctl_returns_a_handle_at_once_and_job_status_follows_the_program() {
    let scratch = Scratch::new();
    let gate = scratch.path("gate");
    let program = gated(&scratch, &gate);
    scratch.config(
        "config.toml",
        &format!("[commands.word_count]\nrun = \"{program}\"\n"),
    );
    let _server = Server::start(&scratch);
    let handle = scratch.call(&["user.word_count"]);
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let status = scratch.call(&["job.status", &format!("job={job}")]);
    assert_eq!(status["state"], "running", "{status}");
    let jobs = scratch.call(&["job.list"]);
    let listed = jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["job"] == job.as_str())
        .cloned()
        .unwrap();
    assert_eq!(listed["command"], "user.word_count");

    fs::write(&gate, "").unwrap();
    let status = scratch.done(&job);
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["result"]["exit"], 0, "{status}");
    assert_eq!(status["result"]["stdout"], "counted\n", "{status}");
}

#[test]
fn omitting_mode_and_mode_async_give_the_same_command_both_run_as_jobs() {
    let mut seen = Vec::new();
    for mode in ["", "mode = \"async\"\n"] {
        let scratch = Scratch::new();
        let program = scratch.program("p", "echo ran");
        scratch.config(
            "config.toml",
            &format!("[commands.x]\nrun = \"{program}\"\n{mode}"),
        );
        let _server = Server::start(&scratch);
        let methods = scratch.call(&["rpc.discover"])["methods"].clone();
        let method = methods
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == "user.x")
            .cloned()
            .unwrap();
        // The program's path differs between the two directories.
        let description = method["description"]
            .as_str()
            .unwrap()
            .replace(&program, "P");
        seen.push((description, method["x-params-schema"].clone()));
        assert_eq!(scratch.run_job("user.x")["stdout"], "ran\n");
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn a_missing_program_is_1004_at_dispatch_and_the_working_directory_is_not_searched() {
    let scratch = Scratch::new();
    // A program of that name in the session's working directory, and
    // another on PATH.
    scratch.program_in("work", "planted", "echo planted");
    scratch.program("on_path", "echo found");
    scratch.config(
        "config.toml",
        "[commands.missing_binary]\nrun = \"/no/such/program\"\n\
         [commands.planted]\nrun = \"planted\"\n\
         [commands.on_path]\nrun = \"on_path\"\n",
    );
    let path = format!("{}:/usr/bin:/bin", scratch.path("bin").display());
    let _server = Server::start_with(&scratch, &path, &[]);
    for method in ["user.missing_binary", "user.planted"] {
        let output = scratch.ctl(&[method]);
        assert_eq!(output.status.code(), Some(1), "{method}");
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["code"], 1004, "{method}: {error}");
        assert_eq!(error["data"]["kind"], "user.program_missing", "{error}");
    }
    assert_eq!(scratch.call(&["job.list"])["jobs"], json!([]));
    assert_eq!(scratch.run_job("user.on_path")["stdout"], "found\n");
}

#[test]
fn the_program_gets_the_sessions_own_socket_and_name_not_those_of_pathlamp_own_environment() {
    let scratch = Scratch::new();
    let program = scratch.program(
        "p",
        "printf '%s|%s' \"${PATHLAMP_SOCKET-unset}\" \"${PATHLAMP_SESSION-unset}\"",
    );
    scratch.config(
        "config.toml",
        &format!("[commands.env]\nrun = \"{program}\"\n"),
    );
    let _server = Server::start_with(&scratch, "/usr/bin:/bin", &[("PATHLAMP_SESSION", "outer")]);
    let socket = scratch.path("run").join("pathlamp").join("u1.sock");
    assert_eq!(
        scratch.run_job("user.env")["stdout"],
        format!("{}|u1", socket.display())
    );
}

#[test]
fn the_user_file_wins_over_base_and_config_reload_replaces_the_set() {
    let scratch = Scratch::new();
    let base = scratch.program("base-x", "echo base");
    let user = scratch.program("user-x", "echo user");
    let newer = scratch.program("newer-x", "echo newer");
    scratch.config("base.toml", &format!("[commands.x]\nrun = \"{base}\"\n"));
    scratch.config(
        "config.toml",
        &format!("[commands.x]\nrun = \"{user}\"\n[commands.removed]\nrun = \"{user}\"\n"),
    );
    let _server = Server::start(&scratch);
    assert_eq!(scratch.user_methods(), ["user.removed", "user.x"]);
    assert_eq!(scratch.run_job("user.x")["stdout"], "user\n");

    scratch.config("config.toml", &format!("[commands.x]\nrun = \"{newer}\"\n"));
    let reloaded = scratch.call(&["config.reload"]);
    assert_eq!(reloaded["failures"], json!([]));
    assert_eq!(scratch.run_job("user.x")["stdout"], "newer\n");
    let output = scratch.ctl(&["user.removed"]);
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], -32601, "{error}");
    assert_eq!(scratch.user_methods(), ["user.x"]);
}

/// Whether process `pid` is gone; a zombie runs nothing and counts.
fn gone(pid: i32) -> bool {
    for _ in 0..400 {
        let state = Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let state = text(&state.stdout);
        if state.trim().is_empty() || state.trim().starts_with('Z') {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn ctl_wait_on_a_slow_filter_is_1005_user_timeout_within_a_second_and_leaves_no_process() {
    // A busy machine can make any one run slow: the fastest of some counts.
    let attempt = || {
        let scratch = Scratch::new();
        let pids = scratch.path("pids");
        let program = scratch.program(
            "slow",
            &format!(
                "sleep 2 & echo \"$$ $!\" > '{0}.tmp'; mv '{0}.tmp' '{0}'; wait",
                pids.display()
            ),
        );
        scratch.config(
            "config.toml",
            &format!(
                "[commands.slow_filter]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"200ms\"\n"
            ),
        );
        let _server = Server::start(&scratch);
        let begun = Instant::now();
        let output = scratch.ctl(&["user.slow_filter", "--wait"]);
        let took = begun.elapsed();
        assert_eq!(output.status.code(), Some(1), "{}", text(&output.stderr));
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["code"], 1005, "{error}");
        assert_eq!(error["data"]["kind"], "user.timeout", "{error}");
        let pids = until("the pids", || fs::read_to_string(&pids).ok());
        for pid in pids.split_whitespace() {
            let pid: i32 = pid.parse().unwrap();
            assert!(gone(pid), "process {pid} is still there");
        }
        [took]
    };
    in_turns(1, attempt, |&[took]| took < Duration::from_secs(1))
        .unwrap_or_else(|[took]| panic!("took {took:?}"));
}

#[test]
fn ctl_wait_on_a_filter_that_finishes_in_time_prints_its_result() {
    let scratch = Scratch::new();
    let program = scratch.program("fast", "echo quick");
    scratch.config(
        "config.toml",
        &format!("[commands.fast]\nrun = \"{program}\"\nmode = \"filter\"\ntimeout = \"1m\"\n"),
    );
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.fast", "--wait"]);
    assert_eq!(result["stdout"], "quick\n", "{result}");
    assert_eq!(result["exit"], 0, "{result}");
}

/// Two documents of ten lines in the working directory; their paths.
fn documents(scratch: &Scratch) -> (String, String) {
    let text: String = (1..=10).map(|n| format!("line {n}\n")).collect();
    let paths = ["a.md", "b.md"].map(|name| {
        let path = scratch.path("work").join(name);
        fs::write(&path, &text).unwrap();
        path.display().to_string()
    });
    let [a, b] = paths;
    (a, b)
}

/// The current path and line, from `session.info`.
fn at(scratch: &Scratch) -> Value {
    let location = scratch.call(&["session.info"])["location"].clone();
    if location.is_null() {
        return location;
    }
    json!([location["path"], location["pos"]["line"]])
}

#[test]
fn a_commands_output_runs_in_the_session_and_ctl_wait_shows_what_it_came_to() {
    let scratch = Scratch::new();
    let (a, b) = documents(&scratch);
    let program = scratch.program(
        "p",
        &format!(
            "echo \"nav.goto path='{a}' line=3\"\necho 'not a command'\n\
             echo \"nav.goto path='{b}' line=5\"\necho 'half done' >&2\nexit 1"
        ),
    );
    scratch.config(
        "config.toml",
        &format!("[commands.x]\nrun = \"{program}\"\nstdout = \"commands\"\n"),
    );
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.x", "--wait"]);
    assert_eq!(result["exit"], 1, "{result}");
    assert_eq!(result["stderr"], "half done\n", "{result}");
    assert_eq!(result["commands"]["ran"], 2, "{result}");
    let failed = &result["commands"]["failed"];
    assert_eq!(failed.as_array().unwrap().len(), 1, "{result}");
    assert_eq!(failed[0]["line"], 2, "{result}");
    assert_eq!(failed[0]["text"], "not a command", "{result}");
    assert_eq!(at(&scratch), json!([b, 5]));
    scratch.call(&["nav.back"]);
    assert_eq!(at(&scratch), json!([a, 3]));
}

#[test]
fn a_status_output_is_the_result_s_status_and_runs_nothing() {
    let scratch = Scratch::new();
    let (a, _) = documents(&scratch);
    let program = scratch.program("p", &format!("echo \"  nav.goto path='{a}' line=1 \""));
    scratch.config(
        "config.toml",
        &format!("[commands.x]\nrun = \"{program}\"\nstdout = \"status\"\n"),
    );
    let _server = Server::start(&scratch);
    let result = scratch.call(&["user.x", "--wait"]);
    assert_eq!(result["status"], format!("nav.goto path='{a}' line=1"));
    assert_eq!(result.get("commands"), None, "{result}");
    assert_eq!(at(&scratch), Value::Null);
}

/// A configuration declaring `user.sel`, `user.doc` and `user.none`, each
/// echoing its standard input back with `cat` and asking for the
/// selection, the document and nothing.
fn echoing(scratch: &Scratch) {
    let program = scratch.program("echo-stdin", "cat");
    scratch.config(
        "config.toml",
        &format!(
            "[commands.sel]\nrun = \"{program}\"\nstdin = \"selection\"\n\
             [commands.doc]\nrun = \"{program}\"\nstdin = \"document\"\n\
             [commands.none]\nrun = \"{program}\"\nstdin = \"none\"\n"
        ),
    );
}

fn open_file(scratch: &Scratch, text: &str) {
    let file = scratch.path("work").join("notes.txt");
    fs::write(&file, text).unwrap();
    scratch.call(&["doc.open", &format!("path={}", file.display())]);
}

#[test]
fn stdin_selection_is_the_text_sel_get_reports_for_a_multi_line_selection() {
    let scratch = Scratch::new();
    echoing(&scratch);
    let _server = Server::start(&scratch);
    open_file(&scratch, "alpha\nbeta\ngamma\ndelta\n");
    scratch.call(&[
        "sel.set",
        "--json",
        &json!({"range": {"start": {"offset": 2}, "end": {"offset": 14}}}).to_string(),
    ]);
    let selected = scratch.call(&["sel.get"])["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(selected.contains('\n'), "{selected:?}");
    let result = scratch.run_job("user.sel");
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], selected.as_str(), "{result}");
}

#[test]
fn stdin_selection_without_a_selection_is_empty_and_not_an_error() {
    let scratch = Scratch::new();
    echoing(&scratch);
    let _server = Server::start(&scratch);
    open_file(&scratch, "alpha\nbeta\n");
    let result = scratch.run_job("user.sel");
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], "", "{result}");
}

#[test]
fn stdin_document_is_doc_text_for_a_file_larger_than_a_pipe_buffer() {
    let scratch = Scratch::new();
    echoing(&scratch);
    let _server = Server::start(&scratch);
    let text: String = (0..6000)
        .map(|n| format!("line {n:05} of text\n"))
        .collect();
    assert!(text.len() > 100 * 1024);
    open_file(&scratch, &text);
    let expected = scratch.call(&["doc.text"])["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(expected, text);
    let result = scratch.run_job("user.doc");
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], expected.as_str());
}

#[test]
fn stdin_none_reads_end_of_file_at_once() {
    let scratch = Scratch::new();
    echoing(&scratch);
    let _server = Server::start(&scratch);
    open_file(&scratch, "alpha\n");
    let result = scratch.run_job("user.none");
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], "", "{result}");
}
