//! What a user command's output comes to (`stdout = "commands" |
//! "status" | "ignore"`): `commands` lines dispatched in order on the
//! main thread once the job's result is in, each checked as a request
//! is, a bad one reported and the rest run; a `status` message; the
//! exit status and stderr in the result whatever the mode.

#![cfg(unix)]

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use codeless_command::Event as BusEvent;
use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use codeless_core::runtime::{Event, FrontEnd, Runtime};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A directory with fixture programs, documents and a configuration
/// file, removed when dropped.
struct Config {
    dir: PathBuf,
}

impl Config {
    fn new(name: &str) -> Config {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-output-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Config {
            dir: fs::canonicalize(dir).unwrap(),
        }
    }

    /// A document of ten numbered lines; its path.
    fn document(&self, name: &str) -> String {
        let path = self.dir.join(name);
        let text: String = (1..=10).map(|n| format!("line {n}\n")).collect();
        fs::write(&path, text).unwrap();
        path.display().to_string()
    }

    /// Declares `user.x`, with `fields` added, as a `#!/bin/sh` program
    /// running `body`.
    fn command(&self, fields: &str, body: &str) {
        let program = self.dir.join("x");
        fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            self.dir.join("config.toml"),
            format!("[commands.x]\nrun = \"{}\"\n{fields}\n", program.display()),
        )
        .unwrap();
    }

    fn session(&self) -> Session {
        let session = Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.dir.join("config.toml")),
                ..ConfigSpec::default()
            }),
        );
        assert_eq!(session.config_issues(), []);
        session
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A `sh` line printing `text` as it is.
fn print(text: &str) -> String {
    format!("printf '%s\\n' '{}'", text.replace('\'', "'\\''"))
}

fn goto(path: &str, line: usize) -> String {
    format!("nav.goto path='{path}' line={line}")
}

/// Runs `user.x` and waits for its job's result in the process.
fn run(session: &mut Session) -> Value {
    let handle = session.dispatch("user.x", json!({})).unwrap();
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(TIMEOUT))
        .unwrap_or_else(|e| panic!("user.x: {e:?}"))
}

/// The current path and line.
fn at(session: &Session) -> Option<(String, usize)> {
    session
        .current_location()
        .map(|location| (location.path.clone(), location.pos.line))
}

fn finished(events: &Receiver<BusEvent>) -> Vec<Value> {
    events
        .try_iter()
        .filter(|event| event.name == "user.finished")
        .map(|event| event.data)
        .collect()
}

struct Quiet;

impl FrontEnd for Quiet {
    type Size = ();

    fn resize(&mut self, _: &mut Session, _: ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn commands_lines_run_in_order_on_the_main_thread_when_the_loop_collects_the_job() {
    let config = Config::new("loop");
    let (a, b) = (config.document("a.md"), config.document("b.md"));
    config.command(
        "stdout = \"commands\"",
        &format!("{}\n{}", print(&goto(&a, 3)), print(&goto(&b, 5))),
    );
    let session = config.session();
    let events = session.registry().bus().subscribe("user.finished");
    let mut runtime = Runtime::new(session, Quiet, ());
    runtime
        .sender()
        .send(Event::Command {
            method: "user.x".to_owned(),
            params: json!({}),
            reply: None,
        })
        .unwrap();
    // Each turn waits for an event: the command, then the worker's wake.
    let event = loop {
        runtime.turn().unwrap();
        if let Ok(event) = events.try_recv() {
            break event;
        }
    };
    assert_eq!(event.data["state"], "done", "{}", event.data);
    assert_eq!(
        event.data["result"]["commands"],
        json!({"ran": 2, "failed": []})
    );
    let session = runtime.session_mut();
    assert_eq!(at(session), Some((b.clone(), 5)));
    session.dispatch("nav.back", json!({})).unwrap();
    assert_eq!(at(session), Some((a, 3)), "the first line ran first");
}

#[test]
fn an_invalid_line_is_reported_with_why_and_the_lines_around_it_still_run() {
    let config = Config::new("invalid");
    let (a, b) = (config.document("a.md"), config.document("b.md"));
    config.command(
        "stdout = \"commands\"",
        &[
            print(&goto(&a, 3)),
            print("this is not a command"),
            print(&goto(&b, 5)),
        ]
        .join("\n"),
    );
    let mut session = config.session();
    let events = session.registry().bus().subscribe("user.finished");
    let result = run(&mut session);
    let failed = &result["commands"]["failed"];
    assert_eq!(result["commands"]["ran"], 2, "{result}");
    assert_eq!(failed.as_array().unwrap().len(), 1, "{result}");
    assert_eq!(failed[0]["line"], 2);
    assert_eq!(failed[0]["text"], "this is not a command");
    assert!(
        failed[0]["error"].as_str().unwrap().contains("method"),
        "{result}"
    );
    assert_eq!(at(&session), Some((b, 5)));
    let published = finished(&events);
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["result"], result, "user.finished carries it");
}

#[test]
fn a_line_the_dispatcher_refuses_is_reported_with_its_error() {
    let config = Config::new("refused");
    let a = config.document("a.md");
    config.command(
        "stdout = \"commands\"",
        &[
            print("nav.no_such_command"),
            print(&format!("{} bogus=1", goto(&a, 2))),
            print(&goto(&a, 4)),
        ]
        .join("\n"),
    );
    let mut session = config.session();
    let result = run(&mut session);
    let failed = result["commands"]["failed"].as_array().unwrap().clone();
    assert_eq!(result["commands"]["ran"], 1, "{result}");
    assert_eq!(
        failed.iter().map(|f| f["line"].clone()).collect::<Vec<_>>(),
        [json!(1), json!(2)]
    );
    assert!(
        failed[0]["error"]
            .as_str()
            .unwrap()
            .contains("nav.no_such_command"),
        "{result}"
    );
    assert!(
        failed[1]["error"].as_str().unwrap().contains("bogus"),
        "{result}"
    );
    assert_eq!(at(&session), Some((a, 4)));
}

#[test]
fn a_json_rpc_request_line_runs_like_a_command_string_and_nothing_is_answered() {
    let config = Config::new("request");
    let a = config.document("a.md");
    let request = json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "nav.goto",
        "params": {"path": a, "line": 4}
    });
    config.command("stdout = \"commands\"", &print(&request.to_string()));
    let mut session = config.session();
    let result = run(&mut session);
    assert_eq!(
        result,
        json!({
            "exit": 0,
            "stdout": format!("{request}\n"),
            "stderr": "",
            "truncated": false,
            "commands": {"ran": 1, "failed": []}
        })
    );
    assert_eq!(at(&session), Some((a, 4)));
}

#[test]
fn a_status_command_s_trimmed_output_is_the_status_and_is_never_dispatched() {
    let config = Config::new("status");
    let a = config.document("a.md");
    config.command(
        "stdout = \"status\"",
        &format!(
            "echo; {}; echo '  '",
            print(&format!("  {}  ", goto(&a, 1)))
        ),
    );
    let mut session = config.session();
    let result = run(&mut session);
    assert_eq!(result["status"], goto(&a, 1));
    assert_eq!(result.get("commands"), None);
    assert_eq!(at(&session), None, "nothing moved");
}

#[test]
fn a_status_message_is_cut_to_four_kibibytes() {
    let config = Config::new("status-cut");
    config.command(
        "stdout = \"status\"",
        "head -c 10000 /dev/zero | tr '\\0' x",
    );
    let mut session = config.session();
    let result = run(&mut session);
    assert_eq!(result["status"].as_str().unwrap().len(), 4096);
    assert_eq!(result["stdout"].as_str().unwrap().len(), 10000);
}

#[test]
fn an_ignore_command_s_output_is_kept_raw_with_no_status_and_nothing_dispatched() {
    let config = Config::new("ignore");
    let a = config.document("a.md");
    config.command("stdout = \"ignore\"", &print(&goto(&a, 2)));
    let mut session = config.session();
    let result = run(&mut session);
    assert_eq!(
        result,
        json!({
            "exit": 0,
            "stdout": format!("{}\n", goto(&a, 2)),
            "stderr": "",
            "truncated": false
        })
    );
    assert_eq!(at(&session), None);
}

#[test]
fn an_ignore_command_s_long_output_is_cut_at_one_mebibyte() {
    let config = Config::new("ignore-cut");
    config.command(
        "stdout = \"ignore\"",
        "head -c 1100000 /dev/zero | tr '\\0' x",
    );
    let mut session = config.session();
    let result = run(&mut session);
    assert_eq!(result["stdout"].as_str().unwrap().len(), 1 << 20);
    assert_eq!(result["truncated"], true);
    assert_eq!(result.get("status"), None);
}

#[test]
fn exit_status_and_stderr_are_in_the_result_whatever_the_mode() {
    for stdout in ["commands", "status", "ignore"] {
        let config = Config::new("exit");
        config.command(
            &format!("stdout = \"{stdout}\""),
            "echo 'it broke' >&2; exit 1",
        );
        let mut session = config.session();
        let result = run(&mut session);
        assert_eq!(result["exit"], 1, "{stdout}: {result}");
        assert_eq!(result["stderr"], "it broke\n", "{stdout}: {result}");
    }
}

#[test]
fn a_commands_command_that_exits_1_still_runs_what_it_printed() {
    let config = Config::new("exit-commands");
    let a = config.document("a.md");
    config.command(
        "stdout = \"commands\"",
        &format!("{}\necho 'half done' >&2\nexit 1", print(&goto(&a, 6))),
    );
    let mut session = config.session();
    let result = run(&mut session);
    assert_eq!(result["exit"], 1);
    assert_eq!(result["stderr"], "half done\n");
    assert_eq!(result["commands"], json!({"ran": 1, "failed": []}));
    assert_eq!(at(&session), Some((a, 6)));
}
