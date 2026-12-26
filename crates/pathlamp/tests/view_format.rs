//! `view.format` (code 6, view-format-command), as a black box: the real
//! binary against `pathlamp serve --headless` through `pathlamp ctl`,
//! and `pathlamp render`, which never formats.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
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
struct RuntimeDir(tempfile::TempDir);

impl RuntimeDir {
    fn new() -> RuntimeDir {
        RuntimeDir(common::scratch("cl-fmt-", "/pathlamp/gone.sock"))
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.0
            .path()
            .join("pathlamp")
            .join(format!("{session}.sock"))
    }

    fn pathlamp(&self, args: &[&str]) -> std::process::Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.0.path())
            .env_remove("PATHLAMP_SOCKET")
            .current_dir(repo_root());
        command
    }

    fn ctl(&self, args: &[&str]) -> Output {
        let mut full = vec!["ctl", "--session", "t1"];
        full.extend_from_slice(args);
        let output = self.pathlamp(&full).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn ctl_json(&self, args: &[&str]) -> Value {
        serde_json::from_slice(&self.ctl(args).stdout).unwrap()
    }
}

/// A running `serve --headless`, killed on drop.
struct Server(Child);

impl Server {
    fn start(runtime: &RuntimeDir) -> Server {
        let stderr = runtime.0.path().join("t1.stderr");
        let child = runtime
            .pathlamp(&["serve", "--headless", "--session", "t1", "--size", "100x30"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let path = runtime.socket("t1");
        until("the socket to accept connections", || {
            common::assert_running(&mut server.0, &path, &stderr);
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

fn minified() -> String {
    let items: Vec<String> = (0..12)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    format!("[{}]\n", items.join(","))
}

fn lines(render: &Value) -> Vec<String> {
    render["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn ctl_view_format_formats_the_document_and_back() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime);
    // The test starts from a document as written; `format.auto` has its
    // own tests.
    runtime.ctl(&["config.set", "name=format.auto", "value=never"]);
    let dir = tempfile::Builder::new()
        .prefix("cl-fmt-file-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("data.json");
    fs::write(&file, minified()).unwrap();
    runtime.ctl(&["doc.open", &format!("path={}", file.display())]);
    let before = lines(&runtime.ctl_json(&["view.render"]));
    assert!(
        before.iter().any(|l| l.starts_with("[{\"id\":0")),
        "{before:?}"
    );
    let on = runtime.ctl_json(&["view.format"]);
    assert_eq!(
        on,
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    let formatted = lines(&runtime.ctl_json(&["view.render"]));
    assert!(
        formatted
            .iter()
            .any(|l| l.contains("\"label\": \"item 3\"")),
        "{formatted:?}"
    );
    let info = runtime.ctl_json(&["view.info"]);
    assert_eq!(
        info["format"],
        json!({"kind": "json", "enabled": true, "formatted": true})
    );
    let off = runtime.ctl_json(&["view.format", "enabled=false"]);
    assert_eq!(off["formatted"], json!(false));
    assert_eq!(lines(&runtime.ctl_json(&["view.render"])), before);
}

#[test]
fn render_of_a_one_line_json_file_prints_it_as_written() {
    let dir = tempfile::Builder::new()
        .prefix("cl-fmt-render-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("data.json");
    let text = minified();
    fs::write(&file, &text).unwrap();
    let output = common::pathlamp()
        .args([
            "--set",
            "format.auto=always",
            "render",
            "--no-query",
            "--width",
            "400",
            "--color",
            "never",
        ])
        .arg(&file)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), text);
}

#[test]
fn a_json_lines_file_opens_formatted_in_the_real_binary() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime);
    let file = repo_root().join("fixtures/data/events.jsonl");
    runtime.ctl(&["doc.open", &format!("path={}", file.display())]);
    let info = runtime.ctl_json(&["view.info"]);
    assert_eq!(
        info["format"],
        json!({"kind": "jsonl", "enabled": true, "formatted": true})
    );
    let shown = lines(&runtime.ctl_json(&["view.render"]));
    assert!(
        shown
            .iter()
            .any(|l| l.contains("\"event\": \"order placed\"")),
        "{shown:?}"
    );
}

/// What `pathlamp render --width 40` printed for [`MARKDOWN`] before
/// markdown could be shown as it is written.
const RENDERED: &str = "\
# Title

A link over two lines.

• item

 a │ b
───┼───
 1 │ 2
";

/// Markdown that a rendered view shows otherwise.
const MARKDOWN: &str = "\
---
title: T
---

# Title

A [link](a.md) over
two lines.

- item

| a | b |
|---|---|
| 1 | 2 |

[ref]: a.md
";

#[test]
fn ctl_view_format_shows_markdown_as_it_is_written_and_back() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime);
    let dir = tempfile::Builder::new()
        .prefix("cl-fmt-written-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("doc.md");
    fs::write(&file, MARKDOWN).unwrap();
    runtime.ctl(&["doc.open", &format!("path={}", file.display())]);
    let rendered = lines(&runtime.ctl_json(&["view.render"]));
    let written = json!({"kind": "markdown", "enabled": false, "formatted": false});
    assert_eq!(runtime.ctl_json(&["view.format"]), written);
    assert_eq!(runtime.ctl_json(&["view.info"])["format"], written);
    let shown = lines(&runtime.ctl_json(&["view.render"]));
    for line in ["A [link](a.md) over", "|---|---|", "[ref]: a.md"] {
        assert!(shown.iter().any(|row| row == line), "{line}: {shown:#?}");
    }
    assert_eq!(
        runtime.ctl_json(&["view.format"]),
        json!({"kind": "markdown", "enabled": true, "formatted": true})
    );
    assert_eq!(lines(&runtime.ctl_json(&["view.render"])), rendered);
}

/// `pathlamp render` prints markdown rendered, as before: there is no
/// option for the other view.
#[test]
fn render_of_a_markdown_file_prints_it_rendered() {
    let dir = tempfile::Builder::new()
        .prefix("cl-fmt-render-md-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("doc.md");
    fs::write(&file, MARKDOWN).unwrap();
    let output = common::pathlamp()
        .args(["render", "--no-query", "--width", "40", "--color", "never"])
        .arg(&file)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), RENDERED);
}
