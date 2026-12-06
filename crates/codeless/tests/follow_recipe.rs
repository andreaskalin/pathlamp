//! The agent-hook recipe `scripts/recipes/follow-claude-code.sh`: a
//! `PostToolUse` payload on its standard input becomes one
//! `codeless ctl nav.goto --json OBJECT` call. The payload is
//! hostile input: nothing in it may be run, split or read as an option.
//!
//! Most tests put a fake `codeless` first on `PATH` that records its
//! arguments and standard input; the last ones run the script against
//! a real `codeless serve --headless`. The script needs `jq`, and the
//! tests fail (they do not skip) when it is missing.

#![cfg(unix)]

mod common;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/recipes/follow-claude-code.sh")
}

fn require_jq() {
    let found = Command::new("jq")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    assert!(
        found,
        "jq is not installed: the recipe script and these tests need it \
         (apt-get install jq, or the CI job's install line)"
    );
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

/// A private directory with `bin` (the fake `codeless`), `calls` (what
/// it recorded), `run` (a runtime directory) and `work` (the script's
/// working directory); removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-recipe-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["bin", "calls", "run", "work"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Scratch(fs::canonicalize(dir).unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A `codeless` on `PATH` that writes its arguments, each ended by
    /// a NUL byte, to `calls/call.PID`, and its standard input to
    /// `calls/stdin.PID`.
    fn fake_codeless(&self) {
        let path = self.path("bin").join("codeless");
        let body = format!(
            "#!/bin/sh\nprintf '%s\\0' \"$@\" > '{calls}'/call.$$\ncat > '{calls}'/stdin.$$\n",
            calls = self.path("calls").display()
        );
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The recorded calls: the argument list of each.
    fn calls(&self) -> Vec<Vec<String>> {
        let mut calls = Vec::new();
        for entry in fs::read_dir(self.path("calls")).unwrap() {
            let entry = entry.unwrap();
            if !entry.file_name().to_string_lossy().starts_with("call.") {
                continue;
            }
            let bytes = fs::read(entry.path()).unwrap();
            let mut args: Vec<String> = bytes
                .split(|&b| b == 0)
                .map(|a| String::from_utf8(a.to_vec()).unwrap())
                .collect();
            assert_eq!(args.pop().as_deref(), Some(""), "arguments end in NUL");
            calls.push(args);
        }
        calls
    }

    /// Runs the script with `payload` on its standard input, in
    /// `work`, with `PATH` set to `path_env`.
    ///
    /// A broken pipe while writing the payload means the script exited
    /// before reading it, which it may do (without `jq`, say). The tests
    /// that need the payload read check the calls made, so they fail on
    /// their own; this only waits for the script's result.
    fn run(&self, payload: &[u8], path_env: &str) -> Output {
        let mut command = common::command("/bin/sh");
        command
            .arg(script())
            .env("PATH", path_env)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env_remove("CODELESS_SOCKET")
            .env_remove("CODELESS_SESSION")
            .current_dir(self.path("work"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        match stdin.write_all(payload) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
            Err(error) => panic!("writing the payload to the script: {error}"),
        }
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    /// [`run`](Scratch::run) with the fake `codeless` first on `PATH`.
    fn run_fake(&self, payload: &Value) -> Output {
        self.fake_codeless();
        let path_env = format!("{}:/usr/bin:/bin", self.path("bin").display());
        self.run(payload.to_string().as_bytes(), &path_env)
    }

    /// The one call made, its arguments checked up to the object.
    fn one_goto(&self) -> Value {
        let mut calls = self.calls();
        assert_eq!(calls.len(), 1, "exactly one call: {calls:?}");
        let args = calls.pop().unwrap();
        assert_eq!(args.len(), 4, "ctl, command, --json, object: {args:?}");
        assert_eq!(&args[..3], ["ctl", "nav.goto", "--json"]);
        serde_json::from_str(&args[3]).unwrap()
    }

    /// Nothing the payload held ran: no file named `pwned` anywhere.
    fn assert_nothing_ran(&self) {
        for dir in [self.path("work"), self.0.clone()] {
            assert!(!dir.join("pwned").exists(), "something ran in {dir:?}");
        }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path("work").join(name);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_exit_0(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

const FILE_TEXT: &str = "one\ntwo\nthree\nfour\nfive\n";

fn edit(path: &Path, new_string: &str) -> Value {
    json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "tool_input": {
            "file_path": path.to_str().unwrap(),
            "old_string": "x",
            "new_string": new_string,
        },
    })
}

#[test]
fn edit_goes_to_the_line_where_the_new_text_starts() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", FILE_TEXT);
    let output = scratch.run_fake(&edit(&file, "three\nfour"));
    assert_exit_0(&output);
    assert_eq!(
        scratch.one_goto(),
        json!({"path": file.to_str().unwrap(), "line": 3})
    );
}

#[test]
fn the_start_line_of_the_patch_wins_over_the_search() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", FILE_TEXT);
    let mut payload = edit(&file, "three");
    payload["tool_response"] = json!({"structuredPatch": [{"newStart": 5, "newLines": 1}]});
    let output = scratch.run_fake(&payload);
    assert_exit_0(&output);
    assert_eq!(
        scratch.one_goto(),
        json!({"path": file.to_str().unwrap(), "line": 5})
    );
}

#[test]
fn a_text_not_found_in_the_file_goes_to_line_1() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", FILE_TEXT);
    assert_exit_0(&scratch.run_fake(&edit(&file, "not in the file")));
    assert_eq!(
        scratch.one_goto(),
        json!({"path": file.to_str().unwrap(), "line": 1})
    );
}

#[test]
fn write_goes_to_line_1() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", FILE_TEXT);
    let payload = json!({
        "tool_name": "Write",
        "tool_input": {"file_path": file.to_str().unwrap(), "content": "five\n"},
    });
    assert_exit_0(&scratch.run_fake(&payload));
    assert_eq!(
        scratch.one_goto(),
        json!({"path": file.to_str().unwrap(), "line": 1})
    );
}

const ALPHABET_TEXT: &str = "alpha\nbeta\nGAMMA\nDELTA\n";

/// An Edit payload shaped like the ones Claude Code 2.1.337 sends: the
/// patch has one hunk, and `newStart` is the start of the hunk, which
/// includes the context lines before the change.
fn real_edit(path: &Path, new_start: u64, lines: &[&str]) -> Value {
    json!({
        "cwd": "/x/proj",
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "tool_input": {
            "file_path": path.to_str().unwrap(),
            "old_string": "gamma",
            "new_string": "no such text in the file",
            "replace_all": false,
        },
        "tool_response": {
            "filePath": path.to_str().unwrap(),
            "structuredPatch": [{
                "oldStart": new_start,
                "oldLines": lines.len(),
                "newStart": new_start,
                "newLines": lines.len(),
                "lines": lines,
            }],
            "userModified": false,
            "replaceAll": false,
        },
        "tool_use_id": "T",
        "permission_mode": "auto",
    })
}

fn assert_goes_to(scratch: &Scratch, file: &Path, payload: &Value, line: u64) {
    assert_exit_0(&scratch.run_fake(payload));
    assert_eq!(
        scratch.one_goto(),
        json!({"path": file.to_str().unwrap(), "line": line})
    );
}

#[test]
fn a_hunk_with_leading_context_goes_to_the_first_changed_line() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let payload = real_edit(&file, 1, &[" alpha", " beta", "-gamma", "+GAMMA", " delta"]);
    assert_goes_to(&scratch, &file, &payload, 3);
}

#[test]
fn a_change_on_the_last_line_goes_past_all_the_context() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let payload = real_edit(&file, 1, &[" alpha", " beta", " GAMMA", "-delta", "+DELTA"]);
    assert_goes_to(&scratch, &file, &payload, 4);
}

#[test]
fn a_hunk_far_down_adds_its_context_to_its_start() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let payload = real_edit(
        &file,
        10,
        &[" a", " b", " c", "+inserted", " d", " e", " f"],
    );
    assert_goes_to(&scratch, &file, &payload, 13);
}

#[test]
fn a_hunk_with_no_leading_context_goes_to_its_start() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let payload = real_edit(&file, 1, &["-alpha", "+ALPHA", " beta", " GAMMA", " delta"]);
    assert_goes_to(&scratch, &file, &payload, 1);
}

#[test]
fn a_hunk_that_starts_with_an_addition_goes_to_its_start() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let payload = real_edit(&file, 7, &["+added", " x", " y", " z"]);
    assert_goes_to(&scratch, &file, &payload, 7);
}

#[test]
fn patch_lines_that_are_not_strings_fall_back_to_the_start() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let mut payload = real_edit(&file, 6, &[]);
    payload["tool_response"]["structuredPatch"][0]["lines"] = json!([1, null, "-x"]);
    assert_goes_to(&scratch, &file, &payload, 6);
}

#[test]
fn patch_lines_that_are_no_array_fall_back_to_the_start() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("a.txt", ALPHABET_TEXT);
    let mut payload = real_edit(&file, 6, &[]);
    payload["tool_response"]["structuredPatch"][0]["lines"] = json!("not an array");
    assert_goes_to(&scratch, &file, &payload, 6);
}

#[test]
fn a_write_that_creates_a_file_has_an_empty_patch_and_goes_to_line_1() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("b.txt", "one\ntwo\n");
    let payload = json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Write",
        "tool_input": {"file_path": file.to_str().unwrap(), "content": "one\ntwo\n"},
        "tool_response": {
            "type": "create",
            "filePath": file.to_str().unwrap(),
            "content": "one\ntwo\n",
            "structuredPatch": [],
            "userModified": false,
        },
    });
    assert_goes_to(&scratch, &file, &payload, 1);
}

#[test]
fn hostile_paths_arrive_unchanged_and_nothing_runs() {
    require_jq();
    let names = [
        "a b",
        "q'uo\"te",
        "x=y",
        "=x",
        "$HOME",
        "${HOME}",
        "$(touch pwned)",
        "`touch pwned`",
        "a;touch pwned",
        "a&&touch pwned",
        "*",
        "[a]*?",
        "-rf",
        "--json",
        "-n",
        "12",
        "true",
        "path=evil",
        "with\nnewline",
        "trailing newline\n",
        "esc\u{1b}[31m",
        "tab\there",
        "back\\slash",
        "uni\u{202e}code",
    ];
    for name in names {
        let scratch = Scratch::new();
        let file = scratch.write(name, FILE_TEXT);
        assert_exit_0(&scratch.run_fake(&edit(&file, "two")));
        assert_eq!(
            scratch.one_goto(),
            json!({"path": file.to_str().unwrap(), "line": 2}),
            "{name:?}"
        );
        scratch.assert_nothing_ran();
    }
}

#[test]
fn a_relative_path_is_made_absolute_and_a_leading_dash_is_no_option() {
    require_jq();
    for name in ["-rf", "--json", "=x", "12"] {
        let scratch = Scratch::new();
        let file = scratch.write(name, FILE_TEXT);
        let payload =
            json!({"tool_name": "Write", "tool_input": {"file_path": name, "content": "x"}});
        assert_exit_0(&scratch.run_fake(&payload));
        assert_eq!(
            scratch.one_goto(),
            json!({"path": file.to_str().unwrap(), "line": 1}),
            "{name:?}"
        );
    }
}

#[test]
fn hostile_new_text_is_only_searched_for_and_never_run() {
    require_jq();
    let texts = [
        "$(touch pwned)",
        "`touch pwned`",
        "-x --json",
        "-e pwned",
        "'; touch pwned; '",
        "esc\u{1b}[31m",
        "*",
        "a=b",
        "\\n",
    ];
    for text in texts {
        let scratch = Scratch::new();
        let body = format!("first\nsecond\n{text}\nlast\n");
        let file = scratch.write("f.txt", &body);
        // The text, with a second line of its own after it.
        let payload = edit(
            &file,
            &format!("{text}\nlast\n$(touch pwned)\n`touch pwned`"),
        );
        assert_exit_0(&scratch.run_fake(&payload));
        assert_eq!(
            scratch.one_goto(),
            json!({"path": file.to_str().unwrap(), "line": 3}),
            "{text:?}"
        );
        scratch.assert_nothing_ran();
    }
}

#[test]
fn a_new_text_with_several_hostile_lines_goes_to_its_first() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", "a\n$(touch pwned)\n`touch pwned`\n\u{1b}[2J\n");
    let payload = edit(&file, "$(touch pwned)\n`touch pwned`\n\u{1b}[2J\n");
    assert_exit_0(&scratch.run_fake(&payload));
    assert_eq!(
        scratch.one_goto(),
        json!({"path": file.to_str().unwrap(), "line": 2})
    );
    scratch.assert_nothing_ran();
}

#[test]
fn hostile_patch_fields_never_become_the_line() {
    require_jq();
    for new_start in [
        json!("5; touch pwned"),
        json!(-3),
        json!(0),
        json!(null),
        json!([5]),
    ] {
        let scratch = Scratch::new();
        let file = scratch.write("f.txt", FILE_TEXT);
        let mut payload = edit(&file, "two");
        payload["tool_response"] = json!({"structuredPatch": [{"newStart": new_start}]});
        assert_exit_0(&scratch.run_fake(&payload));
        let object = scratch.one_goto();
        let line = object["line"].as_u64().unwrap();
        assert!(line >= 1, "{new_start}: {object}");
        scratch.assert_nothing_ran();
    }
}

#[test]
fn nothing_to_go_to_exits_0_without_a_call() {
    require_jq();
    let scratch = Scratch::new();
    let missing = scratch.path("work").join("missing.txt");
    let dir = scratch.path("work");
    let payloads = [
        json!({"tool_name": "Edit", "tool_input": {"new_string": "x"}}),
        json!({"tool_name": "Edit", "tool_input": {"file_path": ""}}),
        json!({"tool_name": "Edit", "tool_input": {"file_path": 7}}),
        json!({"tool_name": "Edit", "tool_input": "text"}),
        json!({"tool_name": "Edit"}),
        json!([1, 2]),
        json!("text"),
        edit(&missing, "x"),
        edit(&dir, "x"),
    ];
    for payload in payloads {
        assert_exit_0(&scratch.run_fake(&payload));
        assert_eq!(scratch.calls(), Vec::<Vec<String>>::new(), "{payload}");
    }
    for raw in [&b""[..], b"not json", b"{\"tool_input\": "] {
        scratch.fake_codeless();
        let path_env = format!("{}:/usr/bin:/bin", scratch.path("bin").display());
        assert_exit_0(&scratch.run(raw, &path_env));
        assert_eq!(scratch.calls(), Vec::<Vec<String>>::new());
    }
}

#[test]
fn without_jq_the_script_exits_0_and_does_nothing() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", FILE_TEXT);
    scratch.fake_codeless();
    // A PATH holding the fake `codeless` and nothing else, so no `jq`.
    let output = scratch.run(
        edit(&file, "two").to_string().as_bytes(),
        &scratch.path("bin").display().to_string(),
    );
    assert_exit_0(&output);
    assert_eq!(scratch.calls(), Vec::<Vec<String>>::new());
}

/// A running `serve --headless` session `s1` in `run`, killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let child = common::codeless()
            .args(["serve", "--headless", "--session", "s1", "--size", "100x30"])
            .env("XDG_RUNTIME_DIR", scratch.path("run"))
            .env_remove("CODELESS_SOCKET")
            .current_dir(scratch.path("work"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch.path("run").join("codeless").join("s1.sock");
        until("the socket to accept connections", || {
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

impl Scratch {
    /// Runs the script with the real binary as `codeless` on `PATH`,
    /// finding the session as an agent's hook does: the only one
    /// running.
    fn run_real(&self, payload: &Value) -> Output {
        let link = self.path("bin").join("codeless");
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_codeless"), &link).unwrap();
        let path_env = format!("{}:/usr/bin:/bin", self.path("bin").display());
        self.run(payload.to_string().as_bytes(), &path_env)
    }

    fn history(&self) -> Value {
        let output = common::codeless()
            .args(["ctl", "--session", "s1", "nav.history"])
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env_remove("CODELESS_SOCKET")
            .output()
            .unwrap();
        assert_exit_0(&output);
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

#[test]
fn against_a_running_session_the_location_moves_to_the_file_and_line() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("$(touch pwned) a b=12.txt", FILE_TEXT);
    let _server = Server::start(&scratch);
    assert_exit_0(&scratch.run_real(&edit(&file, "four")));
    let history = scratch.history();
    let entries = history["entries"].as_array().unwrap();
    let last = entries.last().expect("an entry").to_string();
    assert!(
        last.contains(file.to_str().unwrap()) && last.contains("\"line\":4"),
        "history: {history}"
    );
    scratch.assert_nothing_ran();
}

#[test]
fn a_failing_goto_leaves_exit_status_0() {
    require_jq();
    let scratch = Scratch::new();
    // A file that exists but cannot be read: the script's own test
    // passes, and `nav.goto` fails.
    let file = scratch.write("blob.bin", "text");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&file).is_ok() {
        // Running as a user the mode does not bind (root in CI's
        // container): nothing to test.
        return;
    }
    let _server = Server::start(&scratch);
    let payload = json!({"tool_name": "Write", "tool_input": {"file_path": file.to_str().unwrap(), "content": "x"}});
    assert_exit_0(&scratch.run_real(&payload));
    let history = scratch.history();
    assert!(
        !history.to_string().contains("blob.bin"),
        "history: {history}"
    );
}

#[test]
fn with_no_session_running_the_script_exits_0() {
    require_jq();
    let scratch = Scratch::new();
    let file = scratch.write("f.txt", FILE_TEXT);
    assert_exit_0(&scratch.run_real(&edit(&file, "two")));
}

#[test]
fn the_documentation_shows_the_script_in_full() {
    let script = fs::read_to_string(script()).unwrap();
    let docs = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/configuration.md"),
    )
    .unwrap();
    assert!(
        docs.contains(&format!("```sh\n{script}```")),
        "docs/configuration.md, \"Following an agent\", must hold the script as it is"
    );
}
