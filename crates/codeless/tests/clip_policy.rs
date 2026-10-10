//! The clipboard policy, as a black box: the real binary, with the
//! environment `auto` reads set by each test, never inherited. `clip.policy`
//! reports and sets the policy; `clip.copy` uses exactly one mechanism.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };
const HELLO: &str = "\x1b]52;c;aGVsbG8=\x1b\\";
/// The variables `auto` reads; every test removes them all and sets its own.
const SIGNALS: [&str; 4] = ["SSH_CONNECTION", "SSH_TTY", "DISPLAY", "WAYLAND_DISPLAY"];

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

fn fixture() -> PathBuf {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/blocks.md"
    ))
    .canonicalize()
    .unwrap()
}

/// A private runtime directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-pol-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn ctl(&self, session: &str, args: &[&str]) -> Output {
        Command::new(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }

    fn ok(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn err(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    /// An executable script in the scratch directory.
    fn script(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A headless server with exactly the `env` given among the signals.
struct Headless(Child);

impl Headless {
    fn start(scratch: &Scratch, session: &str, env: &[(&str, &str)], set: &[&str]) -> Headless {
        let mut command = Command::new(codeless());
        command.args([
            "serve",
            "--headless",
            "--session",
            session,
            "--size",
            "100x30",
        ]);
        for assignment in set {
            command.args(["--set", assignment]);
        }
        for name in SIGNALS {
            command.env_remove(name);
        }
        let child = command
            .envs(env.iter().copied())
            .env("XDG_RUNTIME_DIR", &scratch.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let server = Headless(child);
        let give_up = Instant::now() + TIMEOUT;
        while scratch.ctl(session, &["rpc.ping"]).status.code() != Some(0) {
            assert!(Instant::now() < give_up, "the server did not come up");
            std::thread::sleep(Duration::from_millis(20));
        }
        server
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The viewer on the fixture with exactly the `env` given among the
/// signals, once its first frame is up.
fn view(scratch: &Scratch, session: &str, env: &[(&str, &str)], set: &[&str]) -> Harness {
    let unset: String = SIGNALS.iter().map(|name| format!(" -u {name}")).collect();
    let vars: String = env.iter().map(|(n, v)| format!(" {n}='{v}'")).collect();
    let sets: String = set.iter().map(|s| format!(" --set '{s}'")).collect();
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec env{unset}{vars} '{}' --no-query{sets} --session {session} '{}'",
        scratch.0.display(),
        codeless().display(),
        fixture().display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| s.rows().iter().any(|r| !r.is_empty()), TIMEOUT)
        .unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

fn wait_for_hello(harness: &Harness) {
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(HELLO),
            TIMEOUT,
        )
        .unwrap();
}

/// Waits until `read` of the file gives `want`: a command policy starts
/// the program and does not wait for it.
fn wait_for_file(path: &Path, want: &str) {
    let give_up = Instant::now() + TIMEOUT;
    while fs::read_to_string(path).ok().as_deref() != Some(want) {
        assert!(
            Instant::now() < give_up,
            "{} never held the text",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

// Acceptance criteria.

#[test]
fn auto_with_ssh_tty_copies_with_osc_52_on_the_pty() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "p1", &[("SSH_TTY", "/dev/pts/9")], &[]);
    assert_eq!(
        scratch.ok("p1", &["clip.copy", "text=hello"]),
        json!({ "bytes": 5, "truncated": false })
    );
    wait_for_hello(&harness);
    assert_eq!(written(&harness).matches("\x1b]52;").count(), 1);
    quit(&harness);
}

#[test]
fn auto_with_no_remote_signal_does_not_use_osc_52_but_the_native_seam() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "p2", &[("DISPLAY", ":0")], &[]);
    let error = scratch.err("p2", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.native_unavailable");
    // Give a stray sequence the time it would need to arrive.
    std::thread::sleep(Duration::from_millis(300));
    assert!(!written(&harness).contains("\x1b]52;"));
    quit(&harness);
}

#[test]
fn policy_off_is_1004_and_writes_nothing_to_the_terminal() {
    let scratch = Scratch::new();
    let harness = view(
        &scratch,
        "p3",
        &[("SSH_TTY", "/dev/pts/9")],
        &["clipboard=off"],
    );
    let error = scratch.err("p3", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.off");
    std::thread::sleep(Duration::from_millis(300));
    assert!(!written(&harness).contains("\x1b]52;"));
    quit(&harness);
}

#[test]
fn ctl_clip_policy_changes_which_mechanism_clip_copy_uses() {
    let scratch = Scratch::new();
    // Local: auto is native, which is not built in yet.
    let harness = view(&scratch, "p4", &[("DISPLAY", ":0")], &[]);
    assert_eq!(
        scratch.err("p4", &["clip.copy", "text=hello"])["code"],
        1004
    );
    assert_eq!(
        scratch.ok("p4", &["clip.policy", "policy=osc52"]),
        json!({ "policy": "osc52", "mechanism": "osc52" })
    );
    scratch.ok("p4", &["clip.copy", "text=hello"]);
    wait_for_hello(&harness);
    assert_eq!(
        scratch.ok("p4", &["clip.policy", "policy=off"]),
        json!({ "policy": "off", "mechanism": "off" })
    );
    assert_eq!(
        scratch.err("p4", &["clip.copy", "text=hello"])["code"],
        1004
    );
    assert_eq!(written(&harness).matches("\x1b]52;").count(), 1);
    quit(&harness);
}

#[test]
fn eternal_terminal_environment_as_documented_is_detected_as_remote_but_unverified() {
    // Research section 0: et forwards TERM and configured variables. No
    // SSH_CONNECTION, SSH_TTY or DISPLAY is documented, so that is the
    // environment simulated here: auto says remote through the missing
    // display. Still UNVERIFIED on a real et session: whether et sets the
    // ssh variables, and whether DISPLAY is ever forwarded through it.
    if cfg!(target_os = "macos") {
        return; // no DISPLAY is normal on macOS: there auto is native
    }
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "et", &[("TERM", "xterm-256color")], &[]);
    assert_eq!(
        scratch.ok("et", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "osc52" })
    );
}

// The command.

#[test]
fn clip_policy_reports_the_configured_policy_and_the_resolved_mechanism() {
    let scratch = Scratch::new();
    let _local = Headless::start(&scratch, "r1", &[("WAYLAND_DISPLAY", "wayland-0")], &[]);
    assert_eq!(
        scratch.ok("r1", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "native" })
    );
    let _ssh = Headless::start(&scratch, "r2", &[("SSH_CONNECTION", "a 1 b 22")], &[]);
    assert_eq!(
        scratch.ok("r2", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "osc52" })
    );
    assert_eq!(
        scratch.ok("r2", &["clip.policy", "policy=native"]),
        json!({ "policy": "native", "mechanism": "native" })
    );
    assert_eq!(
        scratch.ok("r2", &["clip.policy"]),
        json!({ "policy": "native", "mechanism": "native" })
    );
}

#[test]
fn an_invalid_policy_is_invalid_params_and_changes_nothing() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "bad", &[], &["clipboard=off"]);
    for bad in ["policy=bogus", "policy=command:"] {
        let error = scratch.err("bad", &["clip.policy", bad]);
        assert_eq!(error["code"], -32602, "{error}");
        assert_eq!(error["data"]["kind"], "clip.bad_policy");
    }
    assert_eq!(scratch.ok("bad", &["clip.policy"])["policy"], "off");
}

#[test]
fn the_option_is_set_with_the_set_flag_and_listed_by_config() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "opt", &[], &["clipboard=osc52"]);
    assert_eq!(
        scratch.ok("opt", &["clip.policy"]),
        json!({ "policy": "osc52", "mechanism": "osc52" })
    );
    let list = scratch.ok("opt", &["config.list"]);
    let entry = list
        .as_array()
        .or_else(|| list["options"].as_array())
        .unwrap()
        .iter()
        .find(|o| o["name"] == "clipboard")
        .unwrap_or_else(|| panic!("clipboard in {list}"));
    assert_eq!(entry["default"], "auto");
    assert_eq!(entry["value"], "osc52");
    assert!(!entry["description"].as_str().unwrap().is_empty());
}

#[test]
fn run_reports_the_policy_too() {
    let output = Command::new(codeless())
        .args(["run", "--set", "clipboard=off", "clip.policy"])
        .env_remove("CODELESS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        json!({ "policy": "off", "mechanism": "off" })
    );
}

// command:<cmd>

#[test]
fn a_command_policy_runs_the_command_with_the_text_on_stdin_and_needs_no_terminal() {
    let scratch = Scratch::new();
    let sink = scratch.script("sink", "cat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"");
    let out = scratch.0.join("out");
    let policy = format!("command:{} {}", sink.display(), out.display());
    let _server = Headless::start(&scratch, "c1", &[], &[]);
    assert_eq!(
        scratch.ok("c1", &["clip.policy", &format!("policy={policy}")]),
        json!({ "policy": policy, "mechanism": "command" })
    );
    let text = "it's \"quoted\" $(touch pwned) `x`; line\nsecond";
    assert_eq!(
        scratch.ok("c1", &["clip.copy", &format!("text={text}")]),
        json!({ "bytes": text.len(), "truncated": false })
    );
    wait_for_file(&out, text);
}

#[test]
fn a_command_policy_truncates_at_the_cap_like_the_other_mechanisms() {
    let scratch = Scratch::new();
    let sink = scratch.script("sink", "cat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"");
    let out = scratch.0.join("out");
    let policy = format!("clipboard=command:{} {}", sink.display(), out.display());
    let _server = Headless::start(&scratch, "c2", &[], &[&policy]);
    let text = "a".repeat(74_994 + 5);
    let error = scratch.err("c2", &["clip.copy", &format!("text={text}")]);
    assert_eq!(error["code"], 1003);
    assert!(!out.exists());
    assert_eq!(
        scratch.ok(
            "c2",
            &["clip.copy", &format!("text={text}"), "truncate=true"]
        ),
        json!({ "bytes": 74_994, "truncated": true })
    );
    assert_eq!(fs::read_to_string(&out).unwrap().len(), 74_994);
}

#[test]
fn a_failing_command_is_1004_with_its_exit_status() {
    let scratch = Scratch::new();
    let fail = scratch.script("fail", "echo boom >&2; exit 3");
    let policy = format!("clipboard=command:{}", fail.display());
    let _server = Headless::start(&scratch, "c3", &[], &[&policy]);
    let error = scratch.err("c3", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.command_failed");
    assert_eq!(error["data"]["status"], 3);
    assert!(error["message"].as_str().unwrap().contains("boom"));
}

#[test]
fn a_missing_command_is_1004() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "c4", &[], &["clipboard=command:/no/such/clip"]);
    let error = scratch.err("c4", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.command_missing");
}

#[test]
fn a_command_that_hangs_is_stopped_and_is_1004() {
    let scratch = Scratch::new();
    let hang = scratch.script("hang", "exec sleep 30");
    let policy = format!("clipboard=command:{}", hang.display());
    let _server = Headless::start(&scratch, "c5", &[], &[&policy]);
    let started = Instant::now();
    let error = scratch.err("c5", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.command_timeout");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn osc_52_with_no_terminal_under_auto_remote_is_1006() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "n1", &[("SSH_TTY", "/dev/pts/1")], &[]);
    let error = scratch.err("n1", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1006, "{error}");
    assert_eq!(error["data"]["kind"], "term.no_terminal");
}

#[test]
fn a_command_that_runs_two_seconds_returns_from_clip_copy_in_under_500_ms() {
    let scratch = Scratch::new();
    let slow = scratch.script("slow", "exec sleep 2");
    let policy = format!("clipboard=command:{}", slow.display());
    let _server = Headless::start(&scratch, "s1", &[], &[&policy]);
    let started = Instant::now();
    let result = scratch.ok("s1", &["clip.copy", "text=hello"]);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(result, json!({ "bytes": 5, "truncated": false }));
}

// The option is the one source of truth.

#[test]
fn config_set_of_the_option_takes_effect_for_clip_copy() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "o1", &[("SSH_TTY", "/dev/pts/1")], &[]);
    scratch.ok("o1", &["config.set", "name=clipboard", "value=off"]);
    let error = scratch.err("o1", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.off");
    assert_eq!(
        scratch.ok("o1", &["clip.policy"]),
        json!({ "policy": "off", "mechanism": "off" })
    );
}

#[test]
fn clip_policy_sets_the_option() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "o2", &[], &[]);
    scratch.ok("o2", &["clip.policy", "policy=osc52"]);
    assert_eq!(
        scratch.ok("o2", &["config.get", "name=clipboard"]),
        json!("osc52")
    );
}
