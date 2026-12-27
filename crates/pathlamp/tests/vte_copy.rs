//! A copy by OSC 52 in a VTE terminal, which drops it: the real binary
//! in a viewer on a PTY, the test standing in for the terminal. The
//! environment is the one each test sets and no other (the harness
//! clears it), and `PATH` is a scratch directory whose native clipboard
//! program is a fake: the real clipboard is never written.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

use pathlamp_platform::clipboard::{Os, current_os};
use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
/// Wide enough for the status line to show a whole message beside the
/// path.
const SIZE: Size = Size {
    cols: 100,
    rows: 24,
};
const HELLO: &str = "\x1b]52;c;aGVsbG8=\x1b\\";
const DOCUMENT: &str = "Start.\n";

const XTERM: &str = "xterm-256color";
const VTE: (&str, &str) = ("VTE_VERSION", "8403");
const DISPLAY: (&str, &str) = ("DISPLAY", ":0");
const SSH: (&str, &str) = ("SSH_CONNECTION", "a 1 b 22");

/// The replies to the queries: XTVERSION if `version` is given, the
/// colours, and DA1 as `attributes`.
fn replies(version: Option<&str>, attributes: &str) -> String {
    let version = version
        .map(|v| format!("\x1bP>|{v}\x1b\\"))
        .unwrap_or_default();
    format!(
        "{version}\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b[?{attributes}c"
    )
}

/// A viewer as session `v`, its runtime directory and its `PATH`.
struct Viewer {
    harness: Harness,
    root: tempfile::TempDir,
}

/// The viewer on [`DOCUMENT`] on a terminal `term`, with exactly `env`
/// and the policy `clipboard`, once the document is on the screen. With
/// `replies`, the terminal is asked and answers so, and the answers are
/// in before this returns; without, nothing is asked. `program` puts the
/// fake native clipboard program on the `PATH`.
fn start(
    term: &str,
    env: &[(&str, &str)],
    clipboard: &str,
    terminal: Option<&str>,
    program: bool,
) -> Viewer {
    let root = common::scratch("cl-vc-", "/pathlamp/v.sock");
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    if program {
        let stdin = root.path().join("native.stdin");
        let fake = bin.join(common::native_backend().program);
        fs::write(
            &fake,
            format!(
                "#!/bin/sh\n/bin/cat > '{s}.tmp'; /bin/mv '{s}.tmp' '{s}'\n",
                s = stdin.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(root.path().join("doc.md"), DOCUMENT).unwrap();
    let vars: String = env.iter().map(|(n, v)| format!(" {n}='{v}'")).collect();
    let query = match terminal {
        // A deadline far off: the change comes from the reply.
        Some(_) => "--query-timeout 60000",
        None => "--no-query",
    };
    let line = format!(
        "cd '{dir}' && XDG_RUNTIME_DIR='{dir}' exec env{vars} PATH='{}' '{}' {query} \
         --set 'clipboard={clipboard}' --session v doc.md",
        bin.display(),
        env!("CARGO_BIN_EXE_pathlamp"),
        dir = root.path().display(),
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
    let viewer = Viewer { harness, root };
    if let Some(reply) = terminal {
        viewer
            .harness
            .wait_for_output(|bytes| bytes.windows(5).any(|w| w == b"\x1b[>0q"), TIMEOUT)
            .unwrap();
        viewer.harness.send_raw(reply.as_bytes()).unwrap();
        let give_up = Instant::now() + TIMEOUT;
        while viewer.ok("term.caps", json!({}))["query"]["state"] != "answered" {
            assert!(Instant::now() < give_up, "the replies were never taken");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    viewer
}

/// [`start`] in a VTE terminal told by the variable.
fn vte(env: &[(&str, &str)], clipboard: &str) -> Viewer {
    let env = [env, &[VTE]].concat();
    start(XTERM, &env, clipboard, None, true)
}

/// [`start`] in a VTE terminal told by its reply alone.
fn replied(env: &[(&str, &str)], clipboard: &str) -> Viewer {
    let reply = replies(Some("VTE(8403)"), "62");
    start(XTERM, env, clipboard, Some(&reply), true)
}

impl Viewer {
    fn ctl(&self, method: &str, params: &Value) -> Output {
        common::command(Path::new(env!("CARGO_BIN_EXE_pathlamp")))
            .args(["ctl", "--session", "v", method, "--json"])
            .arg(params.to_string())
            .env("XDG_RUNTIME_DIR", self.root.path())
            .output()
            .unwrap()
    }

    fn ok(&self, method: &str, params: Value) -> Value {
        let output = self.ctl(method, &params);
        assert_eq!(output.status.code(), Some(0), "{method}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn err(&self, method: &str, params: Value) -> Value {
        let output = self.ctl(method, &params);
        assert_eq!(output.status.code(), Some(1), "{method}: {output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    fn copy(&self) -> Value {
        self.ok("clip.copy", json!({"text": "hello"}))
    }

    fn refused(&self) -> Value {
        let error = self.err("clip.copy", json!({"text": "hello"}));
        assert_refusal(&error);
        error
    }

    /// Waits until the last row, the status line, holds `part`.
    fn status_shows(&self, part: &str) {
        self.harness
            .wait_for(
                |screen| screen.rows().last().is_some_and(|row| row.contains(part)),
                TIMEOUT,
            )
            .unwrap();
    }

    /// What the fake native program was given, once it has written it.
    fn copied(&self) -> String {
        let path: PathBuf = self.root.path().join("native.stdin");
        let give_up = Instant::now() + TIMEOUT;
        loop {
            if let Ok(text) = fs::read_to_string(&path) {
                return text;
            }
            assert!(
                Instant::now() < give_up,
                "the native program never ran; status: {}",
                self.harness.screen()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits until the copy of `hello` is on the terminal.
    fn sent(&self) {
        self.harness
            .wait_for_output(
                |bytes| String::from_utf8_lossy(bytes).contains(HELLO),
                TIMEOUT,
            )
            .unwrap();
    }

    fn quit(&self) -> String {
        self.harness.send_keys("q").unwrap();
        assert_eq!(self.harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
        String::from_utf8_lossy(&self.harness.output()).into_owned()
    }

    /// Quits: no OSC 52 was ever written.
    fn quit_having_sent_nothing(&self) {
        let output = self.quit();
        assert!(!output.contains("\x1b]52;"), "{output:?}");
    }
}

/// 1004 `clip.osc52_unsupported`, with a message that names the fault.
fn assert_refusal(error: &Value) {
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.osc52_unsupported", "{error}");
    let message = error["message"].as_str().unwrap().to_lowercase();
    assert!(
        message.contains("vte") || message.contains("terminal"),
        "names no terminal: {message}"
    );
    assert!(
        ["drop", "ignore", "does nothing"]
            .iter()
            .any(|word| message.contains(word)),
        "does not say that the copy is dropped: {message}"
    );
}

/// The way out where there is a display.
fn says_native(error: &Value) {
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("clipboard=native"), "{message}");
}

/// The way out where there is none.
fn says_shift_and_mouse(error: &Value) {
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("Shift"), "{message}");
    assert!(message.to_lowercase().contains("mouse"), "{message}");
    assert!(!message.contains("clipboard=native"), "{message}");
}

// Refused, told by the environment or by the reply.

#[test]
fn a_copy_by_osc_52_is_refused_where_the_variable_says_vte() {
    let viewer = vte(&[DISPLAY], "osc52");
    says_native(&viewer.refused());
    viewer.quit_having_sent_nothing();
}

#[test]
fn a_copy_by_osc_52_is_refused_in_a_vte_before_0_52() {
    let env = [("VTE_VERSION", "5100"), DISPLAY];
    let viewer = start(XTERM, &env, "osc52", None, true);
    says_native(&viewer.refused());
    viewer.quit_having_sent_nothing();
}

#[test]
fn a_copy_by_osc_52_is_refused_where_the_reply_says_vte() {
    let viewer = replied(&[DISPLAY], "osc52");
    let caps = viewer.ok("term.caps", json!({}));
    assert_eq!(caps["caps"]["osc52"], false, "{caps}");
    assert_eq!(caps["sources"]["osc52"], "query", "{caps}");
    says_native(&viewer.refused());
    viewer.quit_having_sent_nothing();
}

#[test]
fn term_caps_names_the_environment_for_osc_52_where_the_variable_says_vte() {
    let viewer = vte(&[DISPLAY], "osc52");
    let caps = viewer.ok("term.caps", json!({}));
    assert_eq!(caps["caps"]["osc52"], false, "{caps}");
    assert_eq!(caps["sources"]["osc52"], "env", "{caps}");
    viewer.quit();
}

#[test]
fn with_no_display_the_way_out_is_the_mouse_with_shift() {
    let viewer = vte(&[], "osc52");
    let error = viewer.refused();
    match current_os() {
        Os::Unix => says_shift_and_mouse(&error),
        // Its clipboard needs no display.
        Os::MacOs | Os::Windows => says_native(&error),
    }
    viewer.quit_having_sent_nothing();
}

#[test]
fn auto_over_ssh_is_refused_in_a_vte_terminal_told_by_its_reply() {
    let viewer = replied(&[SSH], "auto");
    says_shift_and_mouse(&viewer.refused());
    viewer.quit_having_sent_nothing();
}

#[test]
fn guard_the_size_cap_comes_before_the_refusal() {
    let viewer = vte(&[DISPLAY], "osc52");
    let error = viewer.err("clip.copy", json!({"text": "a".repeat(74_995)}));
    assert_eq!(error["data"]["kind"], "clip.too_large", "{error}");
    viewer.quit_having_sent_nothing();
}

// `sel.yank`, and the status line.

#[test]
fn a_refused_yank_keeps_the_selection_and_the_status_line_says_what_to_do() {
    let viewer = vte(&[DISPLAY], "osc52");
    viewer.ok(
        "sel.set",
        json!({"range": {"start": {"offset": 0}, "end": {"offset": 5}}}),
    );
    assert_refusal(&viewer.err("sel.yank", json!({"target": "selection"})));
    viewer.status_shows("clipboard=native");
    let kept = viewer.ok("sel.get", json!({}));
    assert_eq!(kept["range"]["end"]["offset"], 5, "{kept}");
    viewer.quit_having_sent_nothing();
}

#[test]
fn with_no_display_the_status_line_says_shift() {
    let viewer = replied(&[SSH], "auto");
    assert_refusal(&viewer.err("sel.yank", json!({"target": "line"})));
    viewer.status_shows("Shift");
    viewer.quit_having_sent_nothing();
}

// Both ways: the other leg carries the copy.

#[test]
fn both_ways_copies_natively_and_names_osc_52_as_the_leg_that_failed() {
    for viewer in [
        vte(&[DISPLAY], "osc52+native"),
        replied(&[DISPLAY], "osc52+native"),
    ] {
        let result = viewer.copy();
        assert_eq!(result["bytes"], 5, "{result}");
        assert_eq!(result["failed"]["mechanism"], "osc52", "{result}");
        assert_eq!(
            result["failed"]["kind"], "clip.osc52_unsupported",
            "{result}"
        );
        says_native(&result["failed"]);
        assert_eq!(viewer.copied(), "hello");
        viewer.quit_having_sent_nothing();
    }
}

#[test]
fn both_ways_with_no_native_program_is_the_refusal() {
    let env = [VTE, DISPLAY];
    let viewer = start(XTERM, &env, "osc52+native", None, false);
    let error = viewer.refused();
    assert_eq!(
        error["data"]["native"]["kind"], "clip.native_missing",
        "{error}"
    );
    viewer.quit_having_sent_nothing();
}

// What stays.

#[test]
fn guard_native_and_auto_on_your_own_machine_copy_as_before() {
    for clipboard in ["native", "auto"] {
        let viewer = vte(&[DISPLAY], clipboard);
        assert_eq!(viewer.copy(), json!({"bytes": 5, "truncated": false}));
        assert_eq!(viewer.copied(), "hello");
        viewer.quit_having_sent_nothing();
    }
}

#[test]
fn guard_a_vte_whose_da1_lists_52_gets_the_copy() {
    for env in [&[DISPLAY][..], &[DISPLAY, VTE]] {
        let reply = replies(Some("VTE(8403)"), "62;52");
        let viewer = start(XTERM, env, "osc52", Some(&reply), true);
        viewer.copy();
        viewer.sent();
        viewer.quit();
    }
}

#[test]
fn guard_in_a_multiplexer_an_inherited_vte_version_refuses_nothing() {
    let cases: [(&str, (&str, &str)); 4] = [
        (XTERM, ("TMUX", "/nonexistent/tmux,1,0")),
        (XTERM, ("ZELLIJ", "0")),
        (XTERM, ("STY", "1.pts-0.host")),
        ("screen-256color", ("STY", "1.pts-0.host")),
    ];
    for (term, multiplexer) in cases {
        let viewer = start(term, &[multiplexer, VTE], "osc52", None, true);
        let caps = viewer.ok("term.caps", json!({}));
        assert_eq!(caps["sources"]["osc52"], "default", "{term} {caps}");
        viewer.copy();
        viewer.sent();
        viewer.quit();
    }
}

#[test]
fn guard_an_xterm_not_known_to_be_vte_gets_the_copy() {
    let silent = start(XTERM, &[SSH], "osc52", None, true);
    let reply = replies(Some("XTerm(390)"), "62");
    let other = start(XTERM, &[SSH], "osc52", Some(&reply), true);
    for viewer in [silent, other] {
        viewer.copy();
        viewer.sent();
        viewer.quit();
    }
}

// `VTE_VERSION` inherited by a terminal started from a VTE terminal: its
// own reply wins.

/// [`start`] with the variable, on a terminal that answers `version`.
fn inherited(version: &str, attributes: &str, clipboard: &str) -> Viewer {
    let reply = replies(Some(version), attributes);
    start(XTERM, &[VTE, DISPLAY], clipboard, Some(&reply), true)
}

#[test]
fn a_terminal_whose_reply_is_not_vtes_gets_the_copy_whatever_the_variable_says() {
    for version in ["XTerm(390)", "WezTerm 20240203-110809-5046fc22"] {
        let viewer = inherited(version, "62", "osc52");
        let caps = viewer.ok("term.caps", json!({}));
        assert_eq!(caps["caps"]["osc52"], false, "{version} {caps}");
        assert_eq!(caps["sources"]["osc52"], "default", "{version} {caps}");
        assert_eq!(viewer.copy(), json!({"bytes": 5, "truncated": false}));
        viewer.sent();
        viewer.quit();
    }
}

#[test]
fn a_yank_there_is_sent_and_the_status_line_says_copied() {
    let viewer = inherited("XTerm(390)", "62", "osc52");
    viewer.ok("sel.yank", json!({"target": "line"}));
    viewer.status_shows("copied 6 bytes");
    viewer.quit();
}

#[test]
fn both_ways_there_has_no_failed_leg() {
    let viewer = inherited("XTerm(390)", "62", "osc52+native");
    assert_eq!(viewer.copy(), json!({"bytes": 5, "truncated": false}));
    viewer.sent();
    assert_eq!(viewer.copied(), "hello");
    viewer.quit();
}

#[test]
fn guard_a_malformed_reply_or_none_keeps_the_refusal() {
    for version in [Some("VTE(abc)"), None] {
        let reply = replies(version, "62");
        let viewer = start(XTERM, &[VTE, DISPLAY], "osc52", Some(&reply), true);
        says_native(&viewer.refused());
        viewer.quit_having_sent_nothing();
    }
}

#[test]
fn guard_such_a_terminal_whose_da1_lists_52_gets_the_copy() {
    let viewer = inherited("XTerm(390)", "62;52", "osc52");
    viewer.copy();
    viewer.sent();
    viewer.quit();
}
