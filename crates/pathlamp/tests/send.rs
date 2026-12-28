//! `user.send_zellij` and `user.send_tmux` as a black box (ext 3,
//! send-adapters): `pathlamp ctl` against a real `serve --headless`
//! whose `PATH` starts with a private `bin` holding stubs named `zellij`
//! and `tmux`. No real multiplexer runs here; each stub records its
//! arguments and its input, one directory per call, in the order the
//! calls came. The real tools are `mux_smoke.rs`'s.
//!
//! Since send-panes-zellij a pairing with zellij and every send to it
//! list the panes first: the stub `zellij` answers the list with
//! `panes.json`, ten shell panes, and [`Scratch::seen`] leaves the list
//! calls out. The list and its check are `send_panes.rs`'s. The same
//! holds for tmux since send-panes-tmux: the stub `tmux` lists
//! `tmux-panes`, ten shell panes `%0` to `%9`; its list and check are
//! `send_panes_tmux.rs`'s.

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

const SESSION: &str = "s1";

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
        let dir = common::scratch("cl-snd-", "/run/pathlamp/s1.sock");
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

    /// `METHOD text=TEXT --wait`, which must succeed: the job's result.
    fn send(&self, method: &str, body: &str) -> Value {
        self.call(&[method, &format!("text={body}"), "--wait"])
    }

    /// `user.send_zellij` as a declared command, which takes no `text`:
    /// its job's result.
    fn run_declared(&self) -> Value {
        self.call(&["user.send_zellij", "--wait"])
    }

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

    /// The jobs but those of pairing (`user.send_pane`, a job for
    /// zellij).
    fn jobs(&self) -> Value {
        let jobs: Vec<Value> = self.call(&["job.list"])["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] != "user.send_pane")
            .cloned()
            .collect();
        Value::Array(jobs)
    }
}

/// A running `serve --headless` reading `config/config.toml`, with
/// `bin` first on its `PATH`; killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        Server::start_on(
            scratch,
            &format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
        )
    }

    fn start_on(scratch: &Scratch, path: &str) -> Server {
        Server::start_with(scratch, path, &[])
    }

    /// Like [`start`](Server::start), with `env` set for the server.
    fn start_with_env(scratch: &Scratch, env: &[(&str, &str)]) -> Server {
        Server::start_with(
            scratch,
            &format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
            env,
        )
    }

    fn start_with(scratch: &Scratch, path: &str, env: &[(&str, &str)]) -> Server {
        Server::start_session(scratch, SESSION, path, env)
    }

    fn start_session(scratch: &Scratch, session: &str, path: &str, env: &[(&str, &str)]) -> Server {
        let config = scratch.path("config").join("config.toml");
        if !config.exists() {
            scratch.config("");
        }
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .pathlamp(
                &[
                    "serve",
                    "--headless",
                    "--session",
                    session,
                    "--size",
                    "80x24",
                ],
                path,
            )
            .env("PATHLAMP_CONFIG", &config)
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
            .join(format!("{session}.sock"));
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

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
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

// Criterion 3: zellij, one call.

#[test]
fn zellij_pastes_with_one_call_the_body_one_argument_after_a_double_dash() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    let result = scratch.send("user.send_zellij", "-hi there");
    assert_eq!(result["exit"], 0, "{result}");
    // Give a call that should not come the time to come.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        scratch.seen(),
        [Seen {
            argv: argv(&[
                "zellij",
                "action",
                "paste",
                "--pane-id",
                "terminal_3",
                "--",
                "-hi there"
            ]),
            input: String::new(),
        }]
    );
}

#[test]
fn what_reaches_zellij_is_the_body_made_safe() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "7");
    scratch.send("user.send_zellij", "a\u{1b}[201~\r\nb\rc\u{e0041}");
    let seen = scratch.seen_n(1);
    assert_eq!(
        seen[0].argv.last().map(String::as_str),
        Some("a^[[201~\nb^Mc\u{fffd}"),
        "{seen:?}"
    );
}

// Criterion 4: tmux, a named buffer.

/// The `-b` value of a tmux call.
fn buffer_of(seen: &Seen) -> String {
    let at = seen
        .argv
        .iter()
        .position(|a| a == "-b")
        .unwrap_or_else(|| panic!("no -b in {seen:?}"));
    seen.argv[at + 1].clone()
}

#[test]
fn tmux_loads_a_buffer_from_its_input_and_pastes_it_into_the_pane_and_the_name_is_new_each_send() {
    let scratch = Scratch::new();
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    let result = scratch.send("user.send_tmux", "line one\nline two");
    assert_eq!(result["exit"], 0, "{result}");
    std::thread::sleep(Duration::from_millis(300));
    let seen = scratch.seen();
    assert_eq!(seen.len(), 2, "{seen:?}");
    let name = buffer_of(&seen[0]);
    assert!(name.starts_with("pathlamp-"), "{name}");
    assert_eq!(
        seen,
        [
            Seen {
                argv: argv(&["tmux", "load-buffer", "-b", &name, "-"]),
                input: "line one\nline two".to_owned(),
            },
            Seen {
                argv: argv(&["tmux", "paste-buffer", "-p", "-d", "-b", &name, "-t", "%3"]),
                input: String::new(),
            },
        ]
    );

    scratch.clear_seen();
    scratch.send("user.send_tmux", "again");
    let again = buffer_of(&scratch.seen_n(1)[0]);
    assert!(again.starts_with("pathlamp-"), "{again}");
    assert_ne!(again, name);
}

#[test]
fn when_the_paste_fails_tmux_is_told_to_delete_the_buffer() {
    let scratch = Scratch::new();
    scratch.stub(
        "tmux",
        "if [ \"$1\" = paste-buffer ]; then echo 'no such pane' >&2; exit 1; fi",
    );
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    let result = scratch.send("user.send_tmux", "body");
    assert_eq!(result["exit"], 1, "{result}");
    assert_eq!(result["stderr"], "no such pane\n", "{result}");
    let seen = scratch.seen_n(3);
    let name = buffer_of(&seen[0]);
    assert_eq!(seen[1].argv[1], "paste-buffer", "{seen:?}");
    assert_eq!(
        seen[2],
        Seen {
            argv: argv(&["tmux", "delete-buffer", "-b", &name]),
            input: String::new(),
        }
    );
}

#[test]
fn with_submit_a_send_and_one_whose_paste_fails_make_these_calls_and_no_others() {
    let scratch = Scratch::new();
    scratch.stub("tmux", "");
    scratch.config("[send.tmux]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.send("user.send_tmux", "body");
    // Give a call that should not come the time to come.
    std::thread::sleep(Duration::from_millis(300));
    let seen = scratch.seen();
    let name = buffer_of(&seen[0]);
    let load = argv(&["tmux", "load-buffer", "-b", &name, "-"]);
    let paste = argv(&["tmux", "paste-buffer", "-p", "-d", "-b", &name, "-t", "%3"]);
    let enter = argv(&["tmux", "send-keys", "-t", "%3", "Enter"]);
    let calls: Vec<_> = seen.into_iter().map(|seen| seen.argv).collect();
    assert_eq!(calls, [load, paste, enter]);

    scratch.stub("tmux", "if [ \"$1\" = paste-buffer ]; then exit 1; fi");
    scratch.clear_seen();
    scratch.send("user.send_tmux", "body");
    std::thread::sleep(Duration::from_millis(300));
    let calls: Vec<_> = scratch.seen().into_iter().map(|seen| seen.argv).collect();
    let name = calls[0][3].clone();
    assert_eq!(
        calls,
        [
            argv(&["tmux", "load-buffer", "-b", &name, "-"]),
            argv(&["tmux", "paste-buffer", "-p", "-d", "-b", &name, "-t", "%3"]),
            argv(&["tmux", "delete-buffer", "-b", &name]),
        ]
    );
}

// Criterion 6: submit.

#[test]
fn with_submit_an_enter_follows_the_body_as_a_call_of_its_own() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    scratch.config(
        "[send.zellij]\nsubmit = true\n\
         [send.tmux]\nsubmit = true\n",
    );
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    scratch.pane("tmux", "%3");

    scratch.send("user.send_zellij", "x");
    let seen = scratch.seen_n(2);
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[0].argv[..3], argv(&["zellij", "action", "paste"]));
    assert_eq!(
        seen[1],
        Seen {
            argv: argv(&["zellij", "action", "write", "--pane-id", "terminal_3", "13"]),
            input: String::new(),
        }
    );

    scratch.clear_seen();
    scratch.send("user.send_tmux", "x");
    let seen = scratch.seen_n(3);
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert_eq!(seen[1].argv[1], "paste-buffer", "{seen:?}");
    assert_eq!(
        seen[2],
        Seen {
            argv: argv(&["tmux", "send-keys", "-t", "%3", "Enter"]),
            input: String::new(),
        }
    );
}

#[test]
fn without_submit_no_call_follows_the_body() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.config("[send.zellij]\nsubmit = false\n");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    scratch.send("user.send_zellij", "x");
    std::thread::sleep(Duration::from_millis(300));
    let seen = scratch.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].argv[2], "paste", "{seen:?}");
}

// Criterion 7: refused before anything starts.

fn assert_refused(scratch: &Scratch, args: &[&str], code: i64, kind: &str) -> Value {
    let error = scratch.refused(args);
    assert_eq!(error["code"], code, "{args:?}: {error}");
    assert_eq!(error["data"]["kind"], kind, "{args:?}: {error}");
    assert_eq!(scratch.jobs(), json!([]), "{args:?}");
    assert_eq!(scratch.seen(), [], "{args:?}");
    error
}

#[test]
fn no_table_or_no_target_is_1004_send_no_target_and_starts_nothing() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    scratch.config("[send.tmux]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    for method in ["user.send_zellij", "user.send_tmux"] {
        assert_refused(&scratch, &[method, "text=hi"], 1004, "send.no_target");
    }
}

#[test]
fn an_empty_text_is_1002_send_empty() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "1");
    scratch.pane("tmux", "%1");
    for method in ["user.send_zellij", "user.send_tmux"] {
        assert_refused(&scratch, &[method, "text="], 1002, "send.empty");
    }
}

#[test]
fn a_body_over_65536_bytes_is_1003_send_too_long_with_the_size_and_the_limit() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "1");
    scratch.pane("tmux", "%1");
    let long = "a".repeat(65537);
    for method in ["user.send_zellij", "user.send_tmux"] {
        let error = assert_refused(
            &scratch,
            &[method, &format!("text={long}")],
            1003,
            "send.too_long",
        );
        assert_eq!(error["data"]["bytes"], 65537, "{error}");
        assert_eq!(error["data"]["limit"], 65536, "{error}");
    }
    // At the limit it goes.
    let result = scratch.send("user.send_zellij", &"a".repeat(65536));
    assert_eq!(result["exit"], 0, "{result}");
}

#[test]
fn a_tool_that_is_not_on_path_is_1004_user_program_missing() {
    let scratch = Scratch::new();
    // `bin` is on PATH but holds no stub, and /usr/bin and /bin are not.
    // Pairing with zellij or tmux lists its panes, so the pane is given
    // to the send.
    let _server = Server::start_on(&scratch, &scratch.path("bin").display().to_string());
    for args in [
        &["user.send_zellij", "text=hi", "pane=1"][..],
        &["user.send_tmux", "text=hi", "pane=%1"][..],
    ] {
        assert_refused(&scratch, args, 1004, "user.program_missing");
    }
}

// Criterion 8: a failing call ends the send; the timeout; job.cancel.

#[test]
fn a_first_call_that_exits_1_ends_the_send_with_its_result() {
    let scratch = Scratch::new();
    scratch.stub(
        "tmux",
        "if [ \"$1\" = load-buffer ]; then echo 'no server' >&2; exit 1; fi",
    );
    scratch.stub("zellij", "echo 'no session' >&2; exit 1");
    scratch.config(
        "[send.tmux]\nsubmit = true\n\
         [send.zellij]\nsubmit = true\n",
    );
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "3");

    let result = scratch.send("user.send_tmux", "body");
    assert_eq!(result["exit"], 1, "{result}");
    assert_eq!(result["stderr"], "no server\n", "{result}");
    std::thread::sleep(Duration::from_millis(300));
    let seen = scratch.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].argv[1], "load-buffer");

    scratch.clear_seen();
    let result = scratch.send("user.send_zellij", "body");
    assert_eq!(result["exit"], 1, "{result}");
    assert_eq!(result["stderr"], "no session\n", "{result}");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(scratch.seen().len(), 1, "{:?}", scratch.seen());
}

/// A stub `zellij` that never ends by itself; its sleeping child's pid
/// goes to `sleeper.pid`.
fn hanging_zellij(scratch: &Scratch) -> PathBuf {
    let pid = scratch.path("sleeper.pid");
    scratch.stub(
        "zellij",
        &format!(
            "sleep 60 & echo $! > '{0}.tmp'; mv '{0}.tmp' '{0}'; wait",
            pid.display()
        ),
    );
    pid
}

#[test]
fn a_hung_tool_is_killed_after_the_send_s_timeout_and_the_job_fails_with_1005_user_timeout() {
    let scratch = Scratch::new();
    let pid = hanging_zellij(&scratch);
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "3");
    let begun = Instant::now();
    let error = scratch.refused(&["user.send_zellij", "text=hi", "--wait"]);
    let elapsed = begun.elapsed();
    assert_eq!(error["code"], 1005, "{error}");
    assert_eq!(error["data"]["kind"], "user.timeout", "{error}");
    assert!(
        elapsed >= Duration::from_secs(9) && elapsed < Duration::from_secs(15),
        "took {elapsed:?}"
    );
    let pid: i32 = fs::read_to_string(&pid).unwrap().trim().parse().unwrap();
    assert!(gone(pid), "the tool's child {pid} is still there");
}

#[test]
fn job_cancel_ends_a_send_and_its_tool() {
    let scratch = Scratch::new();
    let pid = hanging_zellij(&scratch);
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "3");
    let handle = scratch.call(&["user.send_zellij", "text=hi"]);
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let pid: i32 = until("the tool to start", || {
        fs::read_to_string(&pid).ok()?.trim().parse().ok()
    });
    let status = scratch.call(&["job.cancel", &format!("job={job}")]);
    assert_eq!(status["state"], "cancelled", "{status}");
    let waited = scratch.refused(&["job.wait", &format!("job={job}")]);
    assert_eq!(waited["code"], 1005, "{waited}");
    assert!(gone(pid), "the tool's child {pid} is still there");
}

/// The processes a hanging stub left to sleep, ended when dropped, so
/// that a failing test leaves none: each is named by a file.
struct Sleepers(Vec<PathBuf>);

impl Drop for Sleepers {
    fn drop(&mut self) {
        for file in &self.0 {
            let Ok(pid) = fs::read_to_string(file) else {
                continue;
            };
            let pid = pid.trim();
            let seen = Command::new("ps").args(["-o", "args=", "-p", pid]).output();
            if seen.is_ok_and(|seen| text(&seen.stdout).trim() == "sleep 60") {
                let _ = Command::new("kill").args(["-9", pid]).status();
            }
        }
    }
}

/// A stub `tmux` whose `hanging` subcommands never end by themselves;
/// each writes its sleeping child's pid to `<subcommand>.pid`.
fn hanging_tmux(scratch: &Scratch, hanging: &[&str]) -> Sleepers {
    let pids: Vec<PathBuf> = hanging
        .iter()
        .map(|subcommand| scratch.path(&format!("{subcommand}.pid")))
        .collect();
    scratch.stub(
        "tmux",
        &format!(
            "case \"$1\" in {})\n\
             sleep 60 & echo $! > \"{1}/$1.tmp\"; mv \"{1}/$1.tmp\" \"{1}/$1.pid\"; wait;;\n\
             esac",
            hanging.join("|"),
            scratch.root.display()
        ),
    );
    Sleepers(pids)
}

/// The pid in `file`, once it is there.
fn pid_in(file: &PathBuf, what: &str) -> i32 {
    until(what, || fs::read_to_string(file).ok()?.trim().parse().ok())
}

/// Starts a send to tmux and, once it hangs in the paste, cancels its job.
fn cancel_in_the_paste(scratch: &Scratch, sleepers: &Sleepers) {
    let handle = scratch.call(&["user.send_tmux", "text=hi"]);
    let job = handle["job"].as_str().unwrap().to_owned();
    pid_in(&sleepers.0[0], "the paste-buffer to hang");
    scratch.call(&["job.cancel", &format!("job={job}")]);
}

/// The calls of a send that was stopped while it pasted: the load, the
/// paste and one `delete-buffer` of the same buffer.
fn assert_the_buffer_was_deleted_once(scratch: &Scratch) {
    scratch.seen_n(3);
    // Give a call that should not come the time to come.
    std::thread::sleep(Duration::from_millis(500));
    let calls: Vec<_> = scratch.seen().into_iter().map(|seen| seen.argv).collect();
    let name = calls[0][3].clone();
    assert_eq!(
        calls,
        [
            argv(&["tmux", "load-buffer", "-b", &name, "-"]),
            argv(&["tmux", "paste-buffer", "-p", "-d", "-b", &name, "-t", "%3"]),
            argv(&["tmux", "delete-buffer", "-b", &name]),
        ]
    );
}

#[test]
fn job_cancel_of_a_send_that_hangs_in_the_paste_deletes_the_buffer_once() {
    let scratch = Scratch::new();
    let sleepers = hanging_tmux(&scratch, &["paste-buffer"]);
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    cancel_in_the_paste(&scratch, &sleepers);
    assert_the_buffer_was_deleted_once(&scratch);
}

/// Takes the send's real ten seconds: the limit cannot be shortened.
#[test]
fn a_send_over_its_real_ten_seconds_in_the_paste_deletes_the_buffer_once() {
    let scratch = Scratch::new();
    let _sleepers = hanging_tmux(&scratch, &["paste-buffer"]);
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    let error = scratch.refused(&["user.send_tmux", "text=hi", "--wait"]);
    assert_eq!(error["data"]["kind"], "user.timeout", "{error}");
    assert_the_buffer_was_deleted_once(&scratch);
}

/// tmux may have made the buffer before something ended the call.
#[test]
fn a_load_that_a_signal_ended_is_followed_by_one_delete_of_the_buffer() {
    let scratch = Scratch::new();
    scratch.stub("tmux", "if [ \"$1\" = load-buffer ]; then kill -9 $$; fi");
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    let result = scratch.send("user.send_tmux", "body");
    assert_eq!(result["exit"], Value::Null, "{result}");
    std::thread::sleep(Duration::from_millis(500));
    let calls: Vec<_> = scratch.seen().into_iter().map(|seen| seen.argv).collect();
    let name = calls[0][3].clone();
    assert_eq!(
        calls,
        [
            argv(&["tmux", "load-buffer", "-b", &name, "-"]),
            argv(&["tmux", "delete-buffer", "-b", &name]),
        ]
    );
}

#[test]
fn a_delete_buffer_that_hangs_after_a_stopped_send_is_ended_by_a_limit_of_its_own() {
    let scratch = Scratch::new();
    let sleepers = hanging_tmux(&scratch, &["paste-buffer", "delete-buffer"]);
    let _server = Server::start(&scratch);
    scratch.pane("tmux", "%3");
    cancel_in_the_paste(&scratch, &sleepers);
    let pid = pid_in(&sleepers.0[1], "a delete-buffer to hang");
    until("the delete-buffer to be ended", || gone(pid).then_some(()));
}

// A pane set stays through `config.reload`, and setting it again replaces it.

#[test]
fn a_pane_set_stays_after_config_reload_and_setting_it_again_replaces_it() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_1");
    scratch.send("user.send_zellij", "one");
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_1");

    scratch.clear_seen();
    scratch.config("[send.zellij]\nsubmit = false\n");
    scratch.call(&["config.reload"]);
    scratch.send("user.send_zellij", "two");
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_1");

    scratch.clear_seen();
    scratch.pane("zellij", "terminal_2");
    scratch.send("user.send_zellij", "three");
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_2");
}

// Criterion 10: a declaration replaces the shipped command.

#[test]
fn a_declaration_named_send_zellij_replaces_the_shipped_command_until_it_is_removed() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("mine", "");
    scratch.config(
        "[send.zellij]\n\
         [commands.send_zellij]\nrun = \"mine --declared\"\nstdin = \"none\"\n",
    );
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "3");
    let result = scratch.run_declared();
    assert_eq!(result["exit"], 0, "{result}");
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv, argv(&["mine", "--declared"]), "{seen:?}");

    scratch.clear_seen();
    scratch.config("");
    scratch.call(&["config.reload"]);
    scratch.send("user.send_zellij", "shipped");
    let seen = scratch.seen_n(1);
    assert_eq!(
        seen[0].argv[..3],
        argv(&["zellij", "action", "paste"]),
        "{seen:?}"
    );
}

// ext 3, send-adapters-kitty-wezterm: kitty and wezterm, with stubs
// named `kitten` and `wezterm`; no real kitty or wezterm runs here.

const KITTY: &str = "[send.kitty]\nto = \"unix:/nonexistent/kitty\"\n";

#[test]
fn kitty_with_to_is_one_send_text_with_the_body_on_its_input_and_nothing_else() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.config(KITTY);
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    let result = scratch.send("user.send_kitty", "line one\nline two");
    assert_eq!(result["exit"], 0, "{result}");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        scratch.seen(),
        [Seen {
            argv: argv(&[
                "kitten",
                "@",
                "--to",
                "unix:/nonexistent/kitty",
                "send-text",
                "--match",
                "id:7",
                "--bracketed-paste",
                "enable",
                "--stdin"
            ]),
            input: "line one\nline two".to_owned(),
        }]
    );
}

#[test]
fn kitty_without_to_but_with_kitty_listen_on_passes_no_to_and_kitten_reads_the_variable() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "echo \"listen=$KITTY_LISTEN_ON\" >&2");
    let _server = Server::start_with_env(
        &scratch,
        &[("KITTY_LISTEN_ON", "unix:/nonexistent/env-kitty")],
    );
    scratch.pane("kitty", "id:7");
    let result = scratch.send("user.send_kitty", "hi");
    assert_eq!(
        result["stderr"], "listen=unix:/nonexistent/env-kitty\n",
        "{result}"
    );
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        scratch.seen(),
        [Seen {
            argv: argv(&[
                "kitten",
                "@",
                "send-text",
                "--match",
                "id:7",
                "--bracketed-paste",
                "enable",
                "--stdin"
            ]),
            input: "hi".to_owned(),
        }]
    );
}

#[test]
fn kitty_with_neither_to_nor_kitty_listen_on_is_1004_send_kitty_no_socket_and_starts_nothing() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    let error = assert_refused(
        &scratch,
        &["user.send_kitty", "text=hi"],
        1004,
        "send.kitty_no_socket",
    );
    let message = error["message"].to_string();
    assert!(message.contains("`to`"), "{message}");
    assert!(message.contains("KITTY_LISTEN_ON"), "{message}");
}

#[test]
fn wezterm_is_one_paste_with_the_body_on_its_input() {
    let scratch = Scratch::new();
    scratch.stub("wezterm", "");
    let _server = Server::start(&scratch);
    scratch.pane("wezterm", "7");
    let result = scratch.send("user.send_wezterm", "-hi\nthere");
    assert_eq!(result["exit"], 0, "{result}");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        scratch.seen(),
        [Seen {
            argv: argv(&["wezterm", "cli", "send-text", "--pane-id", "7"]),
            input: "-hi\nthere".to_owned(),
        }]
    );
}

#[test]
fn with_submit_a_carriage_return_follows_kitty_and_wezterm_as_a_call_of_its_own() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.stub("wezterm", "");
    scratch.config(
        "[send.kitty]\nto = \"unix:/nonexistent/kitty\"\nsubmit = true\n\
         [send.wezterm]\nsubmit = true\n",
    );
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");

    scratch.send("user.send_kitty", "x");
    let seen = scratch.seen_n(2);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(scratch.seen().len(), 2, "{seen:?}");
    assert_eq!(seen[0].input, "x");
    assert_eq!(
        seen[1],
        Seen {
            argv: argv(&[
                "kitten",
                "@",
                "--to",
                "unix:/nonexistent/kitty",
                "send-text",
                "--match",
                "id:7",
                "--stdin"
            ]),
            input: "\r".to_owned(),
        }
    );

    scratch.clear_seen();
    scratch.send("user.send_wezterm", "x");
    let seen = scratch.seen_n(2);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(scratch.seen().len(), 2, "{seen:?}");
    assert_eq!(
        seen[1],
        Seen {
            argv: argv(&[
                "wezterm",
                "cli",
                "send-text",
                "--no-paste",
                "--pane-id",
                "7"
            ]),
            input: "\r".to_owned(),
        }
    );
}

#[test]
fn without_submit_no_call_follows_kitty_or_wezterm() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.stub("wezterm", "");
    scratch.config(&format!(
        "{KITTY}submit = false\n[send.wezterm]\nsubmit = false\n"
    ));
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");
    scratch.send("user.send_kitty", "x");
    scratch.send("user.send_wezterm", "x");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(scratch.seen().len(), 2, "{:?}", scratch.seen());
}

#[test]
fn what_reaches_kitten_and_wezterm_is_the_body_made_safe() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.stub("wezterm", "");
    scratch.config(&format!("{KITTY}[send.wezterm]\n"));
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");
    scratch.send("user.send_kitty", "a\u{1b}b");
    scratch.send("user.send_wezterm", "a\u{1b}b");
    let seen = scratch.seen_n(2);
    assert_eq!(seen[0].input, "a^[b", "{seen:?}");
    assert_eq!(seen[1].input, "a^[b", "{seen:?}");
}

#[test]
fn kitty_and_wezterm_without_a_target_or_text_start_nothing() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.stub("wezterm", "");
    scratch.config("[send.wezterm]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    for method in ["user.send_kitty", "user.send_wezterm"] {
        assert_refused(&scratch, &[method, "text=hi"], 1004, "send.no_target");
    }
    scratch.config(&format!("{KITTY}[send.wezterm]\n"));
    scratch.call(&["config.reload"]);
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");
    for method in ["user.send_kitty", "user.send_wezterm"] {
        assert_refused(&scratch, &[method, "text="], 1002, "send.empty");
    }
}

#[test]
fn kitten_and_wezterm_that_are_not_on_path_are_1004_user_program_missing() {
    let scratch = Scratch::new();
    scratch.config(&format!("{KITTY}[send.wezterm]\n"));
    let _server = Server::start_on(&scratch, &scratch.path("bin").display().to_string());
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");
    for method in ["user.send_kitty", "user.send_wezterm"] {
        assert_refused(&scratch, &[method, "text=hi"], 1004, "user.program_missing");
    }
}

#[test]
fn a_declaration_named_send_kitty_replaces_the_shipped_command_until_it_is_removed() {
    let scratch = Scratch::new();
    scratch.stub("kitten", "");
    scratch.stub("mine", "");
    scratch.config(&format!(
        "{KITTY}[commands.send_kitty]\nrun = \"mine --declared\"\nstdin = \"none\"\n"
    ));
    let _server = Server::start(&scratch);
    scratch.pane("kitty", "id:7");
    let result = scratch.call(&["user.send_kitty", "--wait"]);
    assert_eq!(result["exit"], 0, "{result}");
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv, argv(&["mine", "--declared"]), "{seen:?}");

    scratch.clear_seen();
    scratch.config(KITTY);
    scratch.call(&["config.reload"]);
    scratch.send("user.send_kitty", "shipped");
    let seen = scratch.seen_n(1);
    assert_eq!(seen[0].argv[..2], argv(&["kitten", "@"]), "{seen:?}");
}

// ext 3, send-pane: the pane is set for the running viewer with
// `user.send_pane`, or given to one send as `pane`.

#[test]
fn user_send_pane_then_each_tool_is_called_with_its_pane() {
    let scratch = Scratch::new();
    for stub in ["zellij", "tmux", "kitten", "wezterm"] {
        scratch.stub(stub, "");
    }
    scratch.config("[send.kitty]\nto = \"unix:/nonexistent/kitty\"\n");
    let _server = Server::start(&scratch);
    let set = scratch.call(&["user.send_pane", "tool=zellij", "pane=terminal_3", "--wait"]);
    assert_eq!(
        (&set["tool"], &set["pane"]),
        (&json!("zellij"), &json!("terminal_3")),
        "{set}"
    );
    scratch.pane("tmux", "%3");
    scratch.pane("kitty", "id:7");
    scratch.pane("wezterm", "7");
    scratch.send("user.send_zellij", "hi");
    assert_eq!(
        scratch.seen_n(1)[0].argv,
        argv(&[
            "zellij",
            "action",
            "paste",
            "--pane-id",
            "terminal_3",
            "--",
            "hi"
        ])
    );
    scratch.clear_seen();
    scratch.send("user.send_tmux", "hi");
    assert_eq!(scratch.seen_n(2)[1].argv[6..], argv(&["-t", "%3"])[..]);
    scratch.clear_seen();
    scratch.send("user.send_kitty", "hi");
    assert_eq!(
        scratch.seen_n(1)[0].argv[5..7],
        argv(&["--match", "id:7"])[..]
    );
    scratch.clear_seen();
    scratch.send("user.send_wezterm", "hi");
    assert_eq!(
        scratch.seen_n(1)[0].argv,
        argv(&["wezterm", "cli", "send-text", "--pane-id", "7"])
    );
}

#[test]
fn user_send_pane_reports_the_panes_set_and_none_in_a_new_viewer() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    assert_eq!(scratch.call(&["user.send_pane"]), json!({"panes": []}));
    assert_eq!(
        scratch.call(&["user.send_pane", "tool=tmux"]),
        json!({"tool": "tmux", "pane": null})
    );
    scratch.pane("tmux", "%3");
    scratch.pane("zellij", "terminal_3");
    assert_eq!(
        scratch.call(&["user.send_pane"]),
        json!({"panes": [
            {"tool": "zellij", "pane": "terminal_3"},
            {"tool": "tmux", "pane": "%3"},
        ]})
    );
    assert_eq!(
        scratch.call(&["user.send_pane", "tool=tmux"]),
        json!({"tool": "tmux", "pane": "%3"})
    );
}

#[test]
fn with_no_pane_set_a_send_is_1004_naming_user_send_pane_and_the_stub_sees_nothing() {
    let scratch = Scratch::new();
    for stub in ["zellij", "tmux", "kitten", "wezterm"] {
        scratch.stub(stub, "");
    }
    scratch.config("[send.zellij]\nsubmit = true\n");
    let _server = Server::start(&scratch);
    for method in [
        "user.send_zellij",
        "user.send_tmux",
        "user.send_kitty",
        "user.send_wezterm",
    ] {
        let error = assert_refused(&scratch, &[method, "text=hi"], 1004, "send.no_target");
        assert!(
            error["message"].to_string().contains("user.send_pane"),
            "{error}"
        );
    }
}

#[test]
fn a_pane_given_to_one_send_is_used_once_and_the_pane_set_is_used_after_it() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    scratch.call(&["user.send_zellij", "text=one", "pane=terminal_5", "--wait"]);
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_5");
    scratch.clear_seen();
    scratch.send("user.send_zellij", "two");
    assert_eq!(scratch.seen_n(1)[0].argv[4], "terminal_3");
    assert_eq!(
        scratch.call(&["user.send_pane", "tool=zellij"])["pane"],
        "terminal_3"
    );
}

#[test]
fn a_pane_given_to_a_send_works_with_none_set() {
    let scratch = Scratch::new();
    scratch.stub("tmux", "");
    let _server = Server::start(&scratch);
    scratch.call(&["user.send_tmux", "text=one", "pane=%9", "--wait"]);
    let seen = scratch.seen_n(2);
    assert_eq!(seen[1].argv[6..], argv(&["-t", "%9"])[..], "{seen:?}");
}

#[test]
fn a_pane_that_is_not_one_is_1001_send_invalid_pane_whether_set_or_given_and_starts_nothing() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let _server = Server::start(&scratch);
    scratch.pane("zellij", "terminal_3");
    for pane in ["-x", "", "window", "terminal_3\u{7}"] {
        let set = format!("pane={pane}");
        let error = scratch.refused(&["user.send_pane", "tool=zellij", &set]);
        assert_eq!(error["code"], 1001, "{pane:?}: {error}");
        assert_eq!(
            error["data"]["kind"], "send.invalid_pane",
            "{pane:?}: {error}"
        );
        assert_refused(
            &scratch,
            &["user.send_zellij", "text=hi", &set],
            1001,
            "send.invalid_pane",
        );
    }
    assert_eq!(
        scratch.call(&["user.send_pane", "tool=zellij"])["pane"],
        "terminal_3"
    );
}

#[test]
fn two_viewers_from_one_configuration_send_each_to_its_own_pane() {
    let scratch = Scratch::new();
    scratch.stub("zellij", "");
    let path = format!("{}:/usr/bin:/bin", scratch.path("bin").display());
    let _first = Server::start_session(&scratch, "s1", &path, &[]);
    let _second = Server::start_session(&scratch, "s2", &path, &[]);
    for (session, pane) in [("s1", "terminal_3"), ("s2", "terminal_5")] {
        let output = scratch
            .pathlamp(&["ctl", "--session", session], "/usr/bin:/bin")
            .args([
                "user.send_pane",
                "tool=zellij",
                &format!("pane={pane}"),
                "--wait",
            ])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    }
    for (session, pane) in [("s2", "terminal_5"), ("s1", "terminal_3")] {
        scratch.clear_seen();
        let output = scratch
            .pathlamp(&["ctl", "--session", session], "/usr/bin:/bin")
            .args(["user.send_zellij", "text=hi", "--wait"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        assert_eq!(scratch.seen_n(1)[0].argv[4], pane);
    }
}
