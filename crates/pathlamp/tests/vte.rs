//! VTE terminals end to end: `pathlamp caps` with `VTE_VERSION`, and
//! the viewer in a PTY, the test standing in for the terminal.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

/// Emphasis, struck text and a link, after a first line that shows the
/// frame is up.
const DOCUMENT: &str = "Start.\n\nAn *emphasised* and a ~~struck~~ word, and a \
                        [link](https://example.com/a).\n";

fn caps(env: &[(&str, &str)]) -> String {
    let output = common::pathlamp()
        .arg("caps")
        .env_clear()
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn caps_in_a_vte_terminal_names_the_environment() {
    let text = caps(&[("TERM", "xterm-256color"), ("VTE_VERSION", "8403")]);
    for line in [
        "italic: true (env)",
        "strikethrough: true (env)",
        "osc8: true (env)",
        "underline: curly (env)",
        "osc52: false (env)",
        "synchronized_output: false (default)",
        "keyboard: legacy (default)",
    ] {
        assert!(text.lines().any(|l| l == line), "no `{line}` in\n{text}");
    }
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

/// A viewer on [`DOCUMENT`] as session `v`, with `vte_version` as
/// `VTE_VERSION` if given, once the document is on the screen.
struct Viewer {
    harness: Harness,
    runtime: tempfile::TempDir,
}

fn view(vte_version: Option<&str>, args: &str) -> Viewer {
    view_on("xterm-256color", vte_version, args)
}

/// [`view`] with `term` as `TERM`.
fn view_on(term: &str, vte_version: Option<&str>, args: &str) -> Viewer {
    let runtime = tempfile::Builder::new()
        .prefix("cl-vte-")
        .tempdir()
        .unwrap();
    let file = runtime.path().join("doc.md");
    fs::write(&file, DOCUMENT).unwrap();
    let variable = vte_version
        .map(|version| format!("VTE_VERSION='{version}' "))
        .unwrap_or_default();
    let line = format!(
        "{variable}XDG_RUNTIME_DIR='{}' exec '{}' {args} --session v '{}'",
        runtime.path().display(),
        env!("CARGO_BIN_EXE_pathlamp"),
        file.display()
    );
    // `sh` is not pathlamp: it gets no `--no-query`.
    let options = Options {
        term: term.into(),
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|screen| screen.contains("Start."), TIMEOUT)
        .unwrap();
    Viewer { harness, runtime }
}

impl Viewer {
    /// `term.caps` over the control socket, once the queries are in
    /// `state`.
    fn caps_when(&self, state: &str) -> Value {
        let socket = self.runtime.path().join("pathlamp").join("v.sock");
        let stream = until("the socket", || Stream::connect(&socket).ok());
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        until(&format!("the query state {state}"), || {
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": "term.caps", "params": {}});
            writeln!(writer, "{request}").unwrap();
            writer.flush().unwrap();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let response: Value = serde_json::from_str(&line).unwrap();
            let caps = response["result"].clone();
            (caps["query"]["state"] == state).then_some(caps)
        })
    }

    /// Quits, and everything the viewer wrote.
    fn quit(self) -> String {
        self.harness.send_keys("q").unwrap();
        assert_eq!(self.harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
        String::from_utf8_lossy(&self.harness.output()).into_owned()
    }
}

/// Whether some SGR sequence in `output` sets the attribute `wanted`
/// (the arguments of 38, 48 and 58 are not attributes).
fn sets_attribute(output: &str, wanted: &str) -> bool {
    output.split("\x1b[").skip(1).any(|rest| {
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == ';' || c == ':'));
        let Some(end) = end.filter(|&end| rest[end..].starts_with('m')) else {
            return false;
        };
        let mut params = rest[..end].split(';');
        while let Some(param) = params.next() {
            if param == wanted {
                return true;
            }
            if matches!(param, "38" | "48" | "58") {
                let skip = match params.next() {
                    Some("5") => 1,
                    Some("2") => 3,
                    _ => 0,
                };
                for _ in 0..skip {
                    params.next();
                }
            }
        }
        false
    })
}

/// Which of italic, strikethrough and OSC 8 `output` uses.
fn used(output: &str) -> [bool; 3] {
    [
        sets_attribute(output, "3"),
        sets_attribute(output, "9"),
        output.contains("\x1b]8;"),
    ]
}

#[test]
fn a_viewer_in_a_vte_terminal_writes_italics_strikethrough_and_links() {
    let viewer = view(Some("8403"), "--no-query");
    let output = viewer.quit();
    assert_eq!(
        used(&output),
        [true; 3],
        "italic, strikethrough, OSC 8 in {output:?}"
    );
}

#[test]
fn a_viewer_told_vte_by_the_reply_draws_with_italics_strikethrough_and_links() {
    // A deadline far off: the change comes from the reply.
    let viewer = view(None, "--query-timeout 60000");
    viewer
        .harness
        .wait_for_output(|bytes| bytes.windows(5).any(|w| w == b"\x1b[>0q"), TIMEOUT)
        .unwrap();
    viewer
        .harness
        .send_raw(b"\x1bP>|VTE(8403)\x1b\\\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b[?62c")
        .unwrap();
    let caps = viewer.caps_when("answered");
    for field in ["italic", "strikethrough", "osc8"] {
        assert_eq!(caps["caps"][field], true, "{field}: {caps}");
        assert_eq!(caps["sources"][field], "query", "{field}: {caps}");
    }
    assert_eq!(caps["caps"]["underline"], "curly");
    assert_eq!(caps["sources"]["underline"], "query");
    viewer
        .harness
        .wait_for_output(
            |bytes| used(&String::from_utf8_lossy(bytes)) == [true; 3],
            TIMEOUT,
        )
        .unwrap();
    let output = viewer.quit();
    assert!(!output.contains("VTE("), "the reply came back: {output:?}");
}

#[test]
fn caps_is_as_before_where_the_variable_does_not_count() {
    let cases: [&[(&str, &str)]; 6] = [
        &[("TERM", "xterm-kitty")],
        &[
            ("TERM", "xterm-256color"),
            ("TMUX", "/nonexistent/tmux,1,0"),
        ],
        &[("TERM", "xterm-256color"), ("STY", "1.pts-0.host")],
        &[("TERM", "xterm-256color"), ("ZELLIJ", "0")],
        &[("TERM", "screen-256color")],
        &[("TERM", "linux")],
    ];
    for env in cases {
        let with = [env, &[("VTE_VERSION", "8403")]].concat();
        assert_eq!(caps(&with), caps(env), "{env:?}");
    }
}

#[test]
fn a_viewer_in_a_plain_xterm_writes_none_of_them() {
    for version in [None, Some("5100")] {
        let output = view(version, "--no-query").quit();
        assert_eq!(used(&output), [false; 3], "{version:?}: {output:?}");
    }
}

/// The control for the two viewer tests of VTE: the document and the
/// check see all three where the terminal is known to draw them.
#[test]
fn a_viewer_in_kitty_writes_all_three() {
    let output = view_on("xterm-kitty", None, "--no-query").quit();
    assert_eq!(used(&output), [true; 3], "{output:?}");
}

#[test]
fn a_forged_reply_changes_no_attribute_and_is_never_written_back() {
    let viewer = view(None, "--query-timeout 60000");
    viewer
        .harness
        .wait_for_output(|bytes| bytes.windows(5).any(|w| w == b"\x1b[>0q"), TIMEOUT)
        .unwrap();
    viewer
        .harness
        .send_raw(
            b"\x1bP>|XVTE(8403) FORGED\x07REPLY\x1b\\\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b[?62c",
        )
        .unwrap();
    let caps = viewer.caps_when("answered");
    for field in ["italic", "strikethrough", "osc8"] {
        assert_eq!(caps["caps"][field], false, "{field}: {caps}");
    }
    assert_eq!(caps["caps"]["underline"], "single");
    let output = viewer.quit();
    assert!(!output.contains("FORGED"), "{output:?}");
}
