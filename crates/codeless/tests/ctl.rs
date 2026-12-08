//! `codeless ctl`, as a black box: the real binary against real
//! `codeless serve --headless` children, each in a private runtime
//! directory.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

/// A private runtime directory, removed on drop.
struct RuntimeDir(PathBuf);

impl RuntimeDir {
    fn new() -> RuntimeDir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-ctl-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        RuntimeDir(dir)
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.0.join("codeless").join(format!("{session}.sock"))
    }

    /// `codeless ARGS` with this runtime directory and no
    /// `CODELESS_SOCKET`.
    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = common::codeless();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .env_remove("CODELESS_SOCKET")
            .current_dir(repo_root());
        command
    }

    fn ctl(&self, args: &[&str]) -> Output {
        let mut command = self.codeless(&[]);
        command.arg("ctl").args(args);
        command.output().unwrap()
    }
}

impl Drop for RuntimeDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A running `serve --headless`, killed on drop.
struct Server(Child);

impl Server {
    fn start(runtime: &RuntimeDir, session: &str) -> Server {
        Server::start_with_config(runtime, session, None)
    }

    /// Like [`start`](Server::start), reading `config` as the user file.
    fn start_with_config(runtime: &RuntimeDir, session: &str, config: Option<&Path>) -> Server {
        let mut command = runtime.codeless(&[
            "serve",
            "--headless",
            "--session",
            session,
            "--size",
            "100x30",
        ]);
        if let Some(config) = config {
            command.env("CODELESS_CONFIG", config);
        }
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let path = runtime.socket(session);
        until("the socket to accept connections", || {
            assert!(server.0.try_wait().unwrap().is_none(), "exited early");
            Stream::connect(&path).ok()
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn ping_by_session_name_exits_0_well_within_half_a_second() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let started = Instant::now();
    let output = runtime.ctl(&["--session", "t1", "rpc.ping"]);
    let took = started.elapsed();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(took < Duration::from_millis(500), "took {took:?}");
    let result: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(result.is_object(), "{result}");
}

#[test]
fn codeless_socket_alone_finds_the_session() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let _other = Server::start(&runtime, "t2");
    let socket = runtime.socket("t1");
    let mut command = runtime.codeless(&["ctl", "rpc.ping"]);
    let output = command.env("CODELESS_SOCKET", &socket).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn the_socket_flag_beats_the_environment() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let socket = runtime.socket("t1");
    let mut command = runtime.codeless(&["ctl", "--socket", socket.to_str().unwrap(), "rpc.ping"]);
    let output = command
        .env("CODELESS_SOCKET", "/nonexistent.sock")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn without_a_session_ctl_exits_3_naming_no_session_found() {
    let runtime = RuntimeDir::new();
    let output = runtime.ctl(&["rpc.ping"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        stderr(&output).contains("no session found"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_named_session_that_does_not_run_exits_3() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let output = runtime.ctl(&["--session", "gone", "rpc.ping"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        stderr(&output).contains("no session found"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn with_two_sessions_and_no_choice_ctl_lists_both_names() {
    let runtime = RuntimeDir::new();
    let _a = Server::start(&runtime, "t1");
    let _b = Server::start(&runtime, "t2");
    let output = runtime.ctl(&["rpc.ping"]);
    assert_eq!(output.status.code(), Some(3));
    let message = stderr(&output);
    assert!(
        message.contains("t1") && message.contains("t2"),
        "{message}"
    );
}

#[test]
fn doc_text_raw_prints_what_codeless_run_prints() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let path = "fixtures/markdown/blocks.md";
    let ctl = runtime.ctl(&[
        "--session",
        "t1",
        "doc.text",
        &format!("path={path}"),
        "--raw",
    ]);
    let run = runtime
        .codeless(&["run", "doc.text", &format!("path={path}"), "--raw"])
        .output()
        .unwrap();
    assert_eq!(ctl.status.code(), Some(0), "{}", stderr(&ctl));
    assert!(!ctl.stdout.is_empty());
    assert_eq!(ctl.stdout, run.stdout);
}

#[test]
fn ctl_raw_view_render_keeps_the_empty_lines() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let dir = std::env::temp_dir().join(format!("codeless-ctl-rawempty-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("gap.txt");
    fs::write(&file, "one\n\ntwo\n").unwrap();
    let ctl = |args: &[&str]| -> Output {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        output
    };
    ctl(&["doc.open", &format!("path={}", file.display())]);
    let json: Value = serde_json::from_str(&stdout(&ctl(&["view.render"]))).unwrap();
    let rows = json["lines"].as_array().unwrap().len();
    let raw = stdout(&ctl(&["--raw", "view.render"]));
    let _ = fs::remove_dir_all(&dir);
    assert!(rows > 3, "the viewport has blank rows too: {rows}");
    assert_eq!(raw.lines().count(), rows, "{raw:?}");
    assert!(
        raw.starts_with("one\n\ntwo\n") || raw.contains("\n\n"),
        "{raw:?}"
    );
}

#[test]
fn json_parameters_and_command_errors_behave_as_in_run() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let output = runtime.ctl(&[
        "--session",
        "t1",
        "doc.open",
        "--json",
        r#"{"path":"fixtures/markdown/blocks.md"}"#,
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let output = runtime.ctl(&["--session", "t1", "doc.open", "path=no/such/file.md"]);
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_str(&stderr(&output)).unwrap();
    assert!(error["code"].is_number(), "{error}");
}

#[test]
fn a_usage_error_exits_2_without_looking_for_a_session() {
    let runtime = RuntimeDir::new();
    for args in [
        &[][..],
        &["--json", "[]", "rpc.ping"],
        &["--json", "{}", "rpc.ping", "a=1"],
        &["--batch", "rpc.ping"],
        &["--batch", "--stream"],
    ] {
        let output = runtime.ctl(args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn a_batched_ping_prints_one_response_with_the_matching_id() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let mut child = runtime
        .codeless(&["ctl", "--session", "t1", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let request = json!({"jsonrpc": "2.0", "id": 42, "method": "rpc.ping"});
    writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 1, "{text}");
    let response: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(response["id"], 42);
    assert!(response["result"].is_object(), "{response}");
}

#[test]
fn session_list_reports_exactly_the_running_sessions() {
    let runtime = RuntimeDir::new();
    let _a = Server::start(&runtime, "t1");
    let _b = Server::start(&runtime, "t2");
    let output = runtime.ctl(&["--session", "t1", "session.list"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let result: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let names: Vec<&str> = result["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["t1", "t2"]);
    assert_eq!(
        result["sessions"][0]["socket"],
        runtime.socket("t1").to_str().unwrap()
    );
}

#[test]
fn session_list_with_nothing_running_is_an_empty_list() {
    let runtime = RuntimeDir::new();
    let output = runtime.ctl(&["session.list"]);
    assert_eq!(output.status.code(), Some(0));
    let result: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(result, json!({"sessions": []}));
}

#[test]
fn session_list_under_codeless_run_is_1004() {
    let output = common::codeless()
        .args(["run", "session.list"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1004);
}

#[test]
fn view_redraw_succeeds_headless_and_term_suspend_is_1006() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let output = runtime.ctl(&["--session", "t1", "view.redraw"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let output = runtime.ctl(&["--session", "t1", "term.suspend"]);
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_str(&stderr(&output)).unwrap();
    assert_eq!(error["code"], 1006);
    assert_eq!(error["data"]["kind"], "term.no_terminal");
}

#[test]
fn stream_prints_the_response_then_events_as_they_arrive() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let mut child = runtime
        .codeless(&[
            "ctl",
            "--session",
            "t1",
            "--stream",
            "events.subscribe",
            r#"patterns=["doc.*"]"#,
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    lines.read_line(&mut line).unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response, json!({}), "{line}");
    let opened = runtime.ctl(&[
        "--session",
        "t1",
        "doc.open",
        "path=fixtures/markdown/blocks.md",
    ]);
    assert_eq!(opened.status.code(), Some(0));
    line.clear();
    lines.read_line(&mut line).unwrap();
    let event: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(event["method"], "event", "{line}");
    assert_eq!(event["params"]["name"], "doc.opened", "{line}");
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn the_session_still_answers_after_streaming_clients_end_their_subscriptions() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    for _ in 0..5 {
        let mut child = runtime
            .codeless(&[
                "ctl",
                "--session",
                "t1",
                "--stream",
                "events.subscribe",
                r#"patterns=["never.published"]"#,
            ])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        lines.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response, json!({}), "{line}");
        child.kill().unwrap();
        child.wait().unwrap();
    }
    let info = runtime.ctl(&["--session", "t1", "session.info"]);
    assert_eq!(info.status.code(), Some(0), "{}", stderr(&info));
    let result: Value = serde_json::from_str(&stdout(&info)).unwrap();
    assert!(result.is_object(), "{result}");
}

#[test]
fn the_history_demo_runs_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let line = |location: &Value| location["pos"]["line"].as_u64().unwrap();
    let a = fs::canonicalize(repo_root().join("fixtures/markdown/prompt.md")).unwrap();
    let b = fs::canonicalize(repo_root().join("fixtures/markdown/idea-review.md")).unwrap();
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
    ctl(&["doc.open", &format!("path={a}")]);
    ctl(&["nav.goto", &format!("path={b}"), "line=40"]);
    let back = ctl(&["nav.back"]);
    assert_eq!((back["path"].as_str().unwrap(), line(&back)), (a, 1));
    let forward = ctl(&["nav.forward"]);
    assert_eq!((forward["path"].as_str().unwrap(), line(&forward)), (b, 40));
    let history = ctl(&["nav.history"]);
    let listed: Vec<String> = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{} {}:{}",
                e["index"],
                e["location"]["path"].as_str().unwrap(),
                line(&e["location"])
            )
        })
        .collect();
    assert_eq!(listed, [format!("0 {a}:1"), format!("1 {b}:40")]);
    assert_eq!(history["index"], 1);
    let jumped = ctl(&["nav.jump", "index=0"]);
    assert_eq!((jumped["path"].as_str().unwrap(), line(&jumped)), (a, 1));
}

#[test]
fn a_search_session_runs_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let path = fs::canonicalize(repo_root().join("fixtures/markdown/idea-review.md")).unwrap();
    ctl(&["doc.open", &format!("path={}", path.display())]);
    let before = ctl(&["session.info"])["location"].clone();
    let started = ctl(&["search.start", "pattern=markless", "case=smart"]);
    assert_eq!(started["match"]["start"]["line"], 12);
    let updated = ctl(&["search.update", "pattern=markless keeps"]);
    assert_eq!(updated["location"]["pos"]["line"], 102);
    ctl(&["search.update", "pattern=markless"]);
    let matches = ctl(&["search.matches"]);
    assert!(!matches["matches"].as_array().unwrap().is_empty());
    assert_eq!(matches["matches"][0]["index"], 0);
    assert_eq!(ctl(&["search.abort"]), before);
    ctl(&["search.start", "pattern=markless"]);
    let accepted = ctl(&["search.accept"]);
    assert_eq!(accepted["pos"]["line"], 12);
    let next = ctl(&["search.next", "count=2"]);
    assert_eq!(next["pos"]["line"], 31);
    assert_eq!(next["wrapped"], false);
    ctl(&["search.clear"]);
    assert_eq!(ctl(&["search.matches"])["matches"], serde_json::json!([]));
    assert_eq!(ctl(&["nav.back"]), before);
}

#[test]
fn follow_and_back_round_trip_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let project = std::env::temp_dir().join(format!("codeless-ctl-follow-{}", std::process::id()));
    let _ = fs::remove_dir_all(&project);
    fs::create_dir_all(&project).unwrap();
    let project = fs::canonicalize(&project).unwrap();
    let (a, b) = (project.join("a.md"), project.join("b.md"));
    fs::write(&a, "# A\n\n[to b](b.md)\n").unwrap();
    fs::write(&b, "# B\n").unwrap();
    ctl(&["doc.open", &format!("path={}", a.display())]);
    let links = ctl(&["doc.links"]);
    assert_eq!(links["links"][0]["id"], "l1");
    let followed = ctl(&["nav.follow", "link=l1"]);
    assert_eq!(followed["kind"], "location");
    assert_eq!(followed["location"]["path"], b.to_str().unwrap());
    let back = ctl(&["nav.back"]);
    assert_eq!(back["path"], a.to_str().unwrap());
    fs::remove_dir_all(project).unwrap();
}

#[test]
fn follow_opens_a_directory_link_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let project = std::env::temp_dir().join(format!("codeless-ctl-dirlink-{}", std::process::id()));
    let _ = fs::remove_dir_all(&project);
    fs::create_dir_all(project.join("sub")).unwrap();
    let project = fs::canonicalize(&project).unwrap();
    fs::write(project.join("sub/inner.md"), "# Inner\n").unwrap();
    let a = project.join("a.md");
    fs::write(&a, "[folder](sub)\n").unwrap();
    ctl(&["doc.open", &format!("path={}", a.display())]);
    let followed = ctl(&["nav.follow", "link=l1"]);
    assert_eq!(followed["kind"], "directory");
    assert_eq!(
        followed["location"]["path"],
        project.join("sub").to_str().unwrap()
    );
    let document = ctl(&["doc.info"]);
    assert_eq!(document["kind"], "directory");
    fs::remove_dir_all(project).unwrap();
}

#[test]
fn marks_work_over_ctl_including_the_quoted_previous_mark() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let line = |location: &Value| location["pos"]["line"].as_u64().unwrap();
    let a = fs::canonicalize(repo_root().join("fixtures/markdown/prompt.md")).unwrap();
    let b = fs::canonicalize(repo_root().join("fixtures/markdown/idea-review.md")).unwrap();
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
    ctl(&["doc.open", &format!("path={a}")]);
    ctl(&["nav.update", "line=5"]);
    ctl(&["mark.set", "name=a"]);
    ctl(&["nav.goto", &format!("path={b}"), "line=40"]);
    let previous = ctl(&["mark.get", "name='"]);
    assert_eq!(
        (previous["path"].as_str().unwrap(), line(&previous)),
        (a, 5)
    );
    let marks = ctl(&["mark.list"]);
    assert_eq!(marks["marks"], serde_json::json!([]));
    ctl(&["nav.goto", &format!("path={a}"), "line=1"]);
    let jumped = ctl(&["mark.jump", "name=a"]);
    assert_eq!((jumped["path"].as_str().unwrap(), line(&jumped)), (a, 5));
}

#[test]
fn a_directory_opens_and_is_sorted_and_filtered_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let opened = ctl(&["dir.open", "path=."]);
    assert_eq!(opened["document"]["kind"], "directory");
    let blocks = ctl(&["doc.blocks"]);
    let count = blocks["blocks"].as_array().unwrap().len();
    assert_eq!(
        count,
        opened["document"]["blocks"].as_array().unwrap().len()
    );
    assert!(count > 0);
    assert_eq!(blocks["blocks"][0]["kind"], "line");
    ctl(&["dir.sort", "by=mtime"]);
    assert_eq!(
        ctl(&["doc.blocks"])["blocks"].as_array().unwrap().len(),
        count
    );
    ctl(&["dir.toggle_hidden"]);
    let with_hidden = ctl(&["doc.blocks"])["blocks"].as_array().unwrap().len();
    assert!(with_hidden > count, "the repository root has dotfiles");
}

#[test]
fn expand_and_collapse_a_directory_in_place_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    ctl(&["dir.open", "path=."]);
    let flat = ctl(&["doc.text"])["text"].as_str().unwrap().to_owned();
    ctl(&["dir.expand", "path=docs"]);
    let tree = ctl(&["doc.text"])["text"].as_str().unwrap().to_owned();
    assert!(tree.lines().count() > flat.lines().count());
    assert!(tree.contains("\n  architecture.md"));
    ctl(&["dir.collapse", "path=docs"]);
    assert_eq!(ctl(&["doc.text"])["text"].as_str().unwrap(), flat);
}

#[test]
fn up_from_a_directory_lands_on_the_entry_it_was_entered_from_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    ctl(&["dir.open", "path=."]);
    let text = ctl(&["doc.text"]);
    let line = text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .position(|name| name == "docs/")
        .expect("the repository root has docs/")
        + 1;
    assert!(line > 1, "docs/ is not the first entry");
    ctl(&["nav.update", &format!("line={line}")]);
    let entered = ctl(&["dir.enter"]);
    assert!(
        entered["location"]["path"]
            .as_str()
            .unwrap()
            .ends_with("/docs")
    );
    let up = ctl(&["dir.up"]);
    assert_eq!(up["location"]["pos"]["line"], line);
}

#[test]
fn up_from_a_file_over_ctl_opens_its_directory_on_the_file() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    ctl(&["nav.goto", "path=README.md"]);
    let up = ctl(&["dir.up"]);
    let text = ctl(&["doc.text"]);
    let line = text["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .position(|name| name == "README.md")
        .expect("the repository root has README.md")
        + 1;
    assert_eq!(up["location"]["pos"]["line"], line);
}

#[test]
fn filter_and_find_a_directory_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let lines = |ctl: &dyn Fn(&[&str]) -> Value| -> Vec<String> {
        let text = ctl(&["doc.text"])["text"].as_str().unwrap().to_owned();
        text.lines().map(str::to_owned).collect()
    };
    ctl(&["dir.open", "path=docs"]);
    let all = lines(&ctl);
    ctl(&["dir.filter", "text=.md"]);
    let narrowed = lines(&ctl);
    assert!(!narrowed.is_empty() && narrowed.len() < all.len());
    assert!(narrowed.iter().all(|n| n.ends_with(".md")));
    ctl(&["dir.filter", "text="]);
    assert_eq!(lines(&ctl), all);
    let found = ctl(&["dir.find", "text=arch", "direction=next"]);
    let line = found["location"]["pos"]["line"].as_u64().unwrap() as usize;
    assert!(all[line - 1].contains("arch"));
}

#[test]
fn fuzzy_filter_a_directory_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    let lines = |ctl: &dyn Fn(&[&str]) -> Value| -> Vec<String> {
        let text = ctl(&["doc.text"])["text"].as_str().unwrap().to_owned();
        text.lines().map(str::to_owned).collect()
    };
    ctl(&["dir.open", "path=docs"]);
    let all = lines(&ctl);
    ctl(&["dir.filter", "text=ac", "mode=fuzzy"]);
    let narrowed = lines(&ctl);
    assert!(!narrowed.is_empty() && narrowed.len() < all.len());
    assert!(narrowed.iter().all(|n| {
        let rest = n.split_once('a').map(|(_, r)| r);
        rest.is_some_and(|r| r.contains('c'))
    }));
    ctl(&["dir.filter", "text="]);
    assert_eq!(lines(&ctl), all);
}

#[test]
fn breadcrumbs_over_ctl_give_the_path_and_the_heading_trail() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    ctl(&["doc.open", "path=docs/command-api.md"]);
    ctl(&["nav.update", "line=9"]);
    let crumbs = ctl(&["nav.breadcrumbs"]);
    let names: Vec<&str> = crumbs["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(&names[names.len() - 2..], ["docs", "command-api.md"]);
    let trail: Vec<&str> = crumbs["heading_trail"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect();
    assert_eq!(trail, ["Command API", "The idea"]);
}

#[test]
fn config_toggle_flips_an_option_and_back_over_ctl() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    assert_eq!(
        ctl(&["config.toggle", "name=tui.breadcrumbs"]),
        Value::Bool(false)
    );
    assert_eq!(
        ctl(&["config.get", "name=tui.breadcrumbs"]),
        Value::Bool(false)
    );
    assert_eq!(
        ctl(&["config.toggle", "name=tui.breadcrumbs"]),
        Value::Bool(true)
    );
}

#[test]
fn filter_lines_runs_over_ctl_and_returns_the_results_document() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1");
    let path = fs::canonicalize(repo_root().join("fixtures/markdown/idea-review.md")).unwrap();
    let output = runtime.ctl(&[
        "--session",
        "t1",
        "search.filter_lines",
        &format!("path={}", path.display()),
        "pattern=markless",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let result: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(result["document"]["kind"], "results");
    assert_eq!(result["document"]["blocks"].as_array().unwrap().len(), 10);
}

#[test]
fn a_binding_added_to_the_config_file_works_after_config_reload_over_ctl() {
    let runtime = RuntimeDir::new();
    let file = runtime.0.join("config.toml");
    fs::write(&file, "").unwrap();
    let _server = Server::start_with_config(&runtime, "t1", Some(&file));
    let ctl = |args: &[&str]| -> Value {
        let mut full = vec!["--session", "t1"];
        full.extend_from_slice(args);
        let output = runtime.ctl(&full);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    assert_eq!(ctl(&["keys.feed", "keys=ctrl-j"])["dispatched"], json!([]));
    fs::write(
        &file,
        "[keys.document]\n\"ctrl-j\" = \"view.scroll unit=line count=5\"\n",
    )
    .unwrap();
    assert_eq!(ctl(&["config.reload"])["failures"], json!([]));
    let fed = ctl(&["keys.feed", "keys=ctrl-j"]);
    assert_eq!(
        fed["dispatched"][0]["command"],
        "view.scroll count=5 unit=line"
    );
}
