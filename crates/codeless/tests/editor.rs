//! `user.open_editor` on the real binary, with the real lookup of
//! `EDITOR` in the child's environment and a bare editor name found on
//! its `PATH`: under `codeless run --batch` (a fresh core, which has a
//! document only when a request opens one) and under `serve
//! --headless` with `codeless ctl`. The editors are stubs that write
//! their arguments to a file; none takes the terminal.

#![cfg(unix)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const SESSION: &str = "ed1";

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A private directory with the configuration, a runtime directory,
/// the document and the stub editors in `bin`; removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-editor-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("run")).unwrap();
        fs::create_dir_all(dir.join("bin")).unwrap();
        let scratch = Scratch(fs::canonicalize(dir).unwrap());
        let mut document = String::new();
        for n in 1..=60 {
            writeln!(document, "row {n:03} of the document").unwrap();
        }
        fs::write(scratch.document(), document).unwrap();
        fs::write(scratch.path("config.toml"), "").unwrap();
        for name in ["vim", "code"] {
            let stub = scratch.path("bin").join(name);
            fs::write(
                &stub,
                format!(
                    "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\n",
                    scratch.capture(name).display()
                ),
            )
            .unwrap();
            fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        }
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The document; its name has a space.
    fn document(&self) -> String {
        self.path("the doc.txt").display().to_string()
    }

    fn capture(&self, stub: &str) -> PathBuf {
        self.path(&format!("{stub}.args"))
    }

    /// What the stub `name` was given.
    fn captured(&self, name: &str) -> Vec<String> {
        fs::read_to_string(self.capture(name))
            .unwrap_or_else(|e| panic!("the stub {name} did not run: {e}"))
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// `codeless ARGS` with this configuration and runtime directory,
    /// `EDITOR` set to `editor`, no `VISUAL`, and the stubs first on
    /// `PATH`.
    fn command(&self, editor: &str, args: &[&str]) -> Command {
        let mut command = common::command(codeless());
        command
            .arg("--config")
            .arg(self.path("config.toml"))
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.0)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()),
            )
            .env("EDITOR", editor)
            .env_remove("VISUAL")
            .env_remove("CODELESS_SOCKET")
            .env_remove("CODELESS_SESSION")
            .env_remove("CODELESS_CONFIG")
            .current_dir(&self.0);
        command
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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

/// `codeless run --batch`, one request at a time.
struct Batch {
    child: Child,
    out: BufReader<std::process::ChildStdout>,
    next: u64,
}

impl Batch {
    fn start(scratch: &Scratch, editor: &str) -> Batch {
        let mut child = scratch
            .command(editor, &["run", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Batch {
            child,
            out,
            next: 1,
        }
    }

    /// The result of `method`, which must succeed.
    fn call(&mut self, method: &str, params: Value) -> Value {
        let response = self.request(method, params);
        response
            .get("result")
            .cloned()
            .unwrap_or_else(|| panic!("{method}: {response}"))
    }

    /// The response to `method`.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{request}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], id, "{response}");
        response
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

/// Opens the document at line 42, column 7, runs `user.open_editor`
/// and waits for its job; the result.
fn open_in_batch(scratch: &Scratch, editor: &str) -> Value {
    let mut batch = Batch::start(scratch, editor);
    batch.call(
        "nav.goto",
        json!({"path": scratch.document(), "line": 42, "col": 7}),
    );
    let handle = batch.call("user.open_editor", json!({}));
    let job = handle["job"]
        .as_str()
        .unwrap_or_else(|| panic!("{handle}"))
        .to_owned();
    // The editor has exited when the command returns, but its job is
    // collected a moment later; `codeless run --batch` has no connection
    // for `job.wait` to wait on while it is still running.
    until("the editor's job to be collected", || {
        let response = batch.request("job.wait", json!({"job": job}));
        match response.get("result") {
            Some(result) => Some(result.clone()),
            None if response["error"]["data"]["kind"] == "job.no_connection" => None,
            None => panic!("job.wait: {response}"),
        }
    })
}

#[test]
fn under_codeless_run_editor_vim_is_found_on_path_and_opened_at_line_and_column() {
    let scratch = Scratch::new();
    let result = open_in_batch(&scratch, "vim");
    assert_eq!(
        result,
        json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(
        scratch.captured("vim"),
        ["+call cursor(42,7)".to_owned(), scratch.document()]
    );
}

#[test]
fn an_editor_with_its_own_wait_flag_keeps_it_before_the_position() {
    let scratch = Scratch::new();
    let result = open_in_batch(&scratch, "code --wait");
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(
        scratch.captured("code"),
        [
            "--wait".to_owned(),
            "--goto".to_owned(),
            format!("{}:42:7", scratch.document())
        ]
    );
}

#[test]
fn codeless_run_with_no_document_is_1001() {
    let scratch = Scratch::new();
    let output = scratch
        .command("vim", &["run", "user.open_editor", "--wait"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1001, "{error}");
    assert!(!scratch.capture("vim").exists());
}

/// `serve --headless` on the session `ed1`; killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let child = scratch
            .command(
                "vim",
                &[
                    "serve",
                    "--headless",
                    "--session",
                    SESSION,
                    "--size",
                    "80x24",
                ],
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("codeless")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept", || {
            assert!(server.0.try_wait().unwrap().is_none(), "exited early");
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

/// `codeless ctl --session ed1 ARGS`, which must succeed; its last line
/// as JSON.
fn ctl(scratch: &Scratch, args: &[&str]) -> Value {
    let output = scratch
        .command("unused", &["ctl", "--session", SESSION])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.lines().last().unwrap()).unwrap()
}

#[test]
fn under_serve_headless_ctl_returns_a_job_handle_and_with_wait_the_result() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let document = scratch.document();
    ctl(
        &scratch,
        &["nav.goto", &format!("path={document}"), "line=42", "col=7"],
    );
    let handle = ctl(&scratch, &["user.open_editor"]);
    assert!(handle["job"].is_string(), "{handle}");
    assert_eq!(
        scratch.captured("vim"),
        ["+call cursor(42,7)".to_owned(), document.clone()]
    );
    fs::remove_file(scratch.capture("vim")).unwrap();
    let result = ctl(&scratch, &["--wait", "user.open_editor"]);
    assert_eq!(
        result,
        json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(
        scratch.captured("vim"),
        ["+call cursor(42,7)".to_owned(), document]
    );
}
