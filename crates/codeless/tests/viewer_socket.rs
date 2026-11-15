//! `codeless FILE` on a terminal listens on a control socket: the
//! real binary in a PTY, its socket in a private runtime directory,
//! spoken to by a raw client.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use codeless_platform::signals::Signal;
use codeless_ptytest::{Harness, Options, Screen, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join(name)
        .canonicalize()
        .unwrap()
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
            "cl-vsock-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        RuntimeDir(dir)
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.0.join("codeless").join(format!("{session}.sock"))
    }
}

impl Drop for RuntimeDir {
    fn drop(&mut self) {
        // A test may have made a directory unwritable.
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// codeless as the direct child (`exec` under `sh`, which sets the
/// environment the harness does not), once the first frame is up.
fn view(runtime: &RuntimeDir, args: &str, file: &Path) -> Harness {
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec '{}' --no-query {args} '{}'",
        runtime.0.display(),
        codeless().display(),
        file.display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| !status_line(s).is_empty(), TIMEOUT)
        .unwrap();
    harness
}

fn status_line(screen: &Screen) -> String {
    screen.rows().last().unwrap().clone()
}

fn document_rows(screen: &Screen) -> Vec<String> {
    let rows = screen.rows();
    rows[..rows.len() - 1].to_vec()
}

/// A raw JSON-RPC client.
struct Client {
    reader: BufReader<Stream>,
    writer: Stream,
}

fn connect(socket: &Path) -> Client {
    let stream = until("the socket to accept connections", || {
        Stream::connect(socket).ok()
    });
    Client {
        reader: BufReader::new(stream.try_clone().unwrap()),
        writer: stream,
    }
}

impl Client {
    fn call(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
        self.writer.flush().unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert!(response.get("error").is_none(), "{method}: {response}");
        response["result"].clone()
    }
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn doc_open_over_the_socket_changes_the_screen() {
    let runtime = RuntimeDir::new();
    let harness = view(
        &runtime,
        "--session v1",
        &fixture("fixtures/markdown/blocks.md"),
    );
    harness
        .wait_for(|s| s.contains("# ATX heading"), TIMEOUT)
        .unwrap();
    let mut client = connect(&runtime.socket("v1"));
    let other = fixture("fixtures/markdown/links.md");
    client.call("doc.open", json!({"path": other}));
    harness
        .wait_for(
            |s| s.contains("# Links") && !s.contains("# ATX heading"),
            TIMEOUT,
        )
        .unwrap();
}

#[test]
fn view_scroll_over_the_socket_scrolls_the_view_the_j_key_does() {
    let runtime = RuntimeDir::new();
    let file = fixture("prompt.md");
    let by_key = view(&runtime, "--session k", &file);
    let start = by_key.screen();
    by_key.send_keys("jjj").unwrap();
    let after_j = by_key
        .wait_for(|s| status_line(s) != status_line(&start), TIMEOUT)
        .unwrap();

    let by_socket = view(&runtime, "--session s", &file);
    let mut client = connect(&runtime.socket("s"));
    client.call("view.scroll", json!({"unit": "line", "count": 3}));
    let after_scroll = by_socket
        .wait_for(|s| status_line(s) != status_line(&start), TIMEOUT)
        .unwrap();
    assert_eq!(document_rows(&after_scroll), document_rows(&after_j));
    assert_eq!(status_line(&after_scroll), status_line(&after_j));

    client.call("view.scroll", json!({"unit": "page"}));
    by_socket
        .wait_for(
            |s| document_rows(s) != document_rows(&after_scroll),
            TIMEOUT,
        )
        .unwrap();
}

#[test]
fn no_socket_leaves_no_socket_file() {
    let runtime = RuntimeDir::new();
    let harness = view(
        &runtime,
        "--no-socket",
        &fixture("fixtures/markdown/blocks.md"),
    );
    assert!(!runtime.socket("n").exists());
    let listed = fs::read_dir(runtime.0.join("codeless"))
        .map(|dir| dir.count())
        .unwrap_or(0);
    assert_eq!(listed, 0);
    quit(&harness);
}

#[test]
fn quitting_removes_the_socket() {
    let runtime = RuntimeDir::new();
    let harness = view(
        &runtime,
        "--session q",
        &fixture("fixtures/markdown/blocks.md"),
    );
    let socket = runtime.socket("q");
    until("the socket", || socket.exists().then_some(()));
    quit(&harness);
    assert!(!socket.exists());
}

#[test]
fn sigterm_removes_the_socket() {
    let runtime = RuntimeDir::new();
    let harness = view(
        &runtime,
        "--session t",
        &fixture("fixtures/markdown/blocks.md"),
    );
    let socket = runtime.socket("t");
    until("the socket", || socket.exists().then_some(()));
    harness.signal(Signal::Term).unwrap();
    harness.wait_exit(TIMEOUT).unwrap();
    assert!(!socket.exists());
}

#[test]
fn ctl_against_a_no_socket_viewer_exits_3() {
    let runtime = RuntimeDir::new();
    let harness = view(
        &runtime,
        "--no-socket",
        &fixture("fixtures/markdown/blocks.md"),
    );
    let output = common::command(codeless())
        .args(["ctl", "--session", "n", "rpc.ping"])
        .env("XDG_RUNTIME_DIR", &runtime.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    quit(&harness);
}

#[test]
fn an_unwritable_socket_directory_leaves_a_working_viewer_with_a_message() {
    let runtime = RuntimeDir::new();
    fs::set_permissions(&runtime.0, fs::Permissions::from_mode(0o500)).unwrap();
    if fs::create_dir(runtime.0.join("probe")).is_ok() {
        return; // running as a user who ignores permissions
    }
    let harness = view(
        &runtime,
        "--session u",
        &fixture("fixtures/markdown/blocks.md"),
    );
    let screen = harness
        .wait_for(|s| status_line(s).contains("socket"), TIMEOUT)
        .unwrap();
    assert!(screen.contains("# ATX heading"), "{screen}");
    harness.send_keys("j").unwrap();
    harness
        .wait_for(|s| s.rows()[0] != "# ATX heading", TIMEOUT)
        .unwrap();
    quit(&harness);
}

#[test]
fn a_session_name_in_use_fails_before_the_terminal_is_entered() {
    let runtime = RuntimeDir::new();
    let first = view(
        &runtime,
        "--session d",
        &fixture("fixtures/markdown/blocks.md"),
    );
    let socket = runtime.socket("d");
    until("the socket", || Stream::connect(&socket).ok());
    let line = format!(
        "XDG_RUNTIME_DIR='{}' '{}' --no-query --session d '{}'",
        runtime.0.display(),
        codeless().display(),
        fixture("fixtures/markdown/links.md").display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let second = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    let status = second.wait_exit(TIMEOUT).unwrap();
    assert_ne!(status.exit_code(), 0, "{}", second.screen());
    assert!(
        second.screen().contains("already running"),
        "{}",
        second.screen()
    );
    quit(&first);
}

#[test]
fn output_that_is_not_a_terminal_opens_no_socket() {
    let runtime = RuntimeDir::new();
    let output = common::command(codeless())
        .args(["--session", "p"])
        .arg(fixture("fixtures/markdown/blocks.md"))
        .env("XDG_RUNTIME_DIR", &runtime.0)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(!runtime.socket("p").exists());
    assert!(!runtime.0.join("codeless").exists());
}
