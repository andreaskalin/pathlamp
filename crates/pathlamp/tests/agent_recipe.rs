//! The recipe for Claude Code in `docs/configuration.md` ("Sending to
//! Claude Code"), loaded from between its marker comments and run as a
//! black box: `pathlamp ctl` against a real `serve --headless` whose
//! `PATH` starts with a stub `zellij` that records each call, one
//! directory per call, in order. No real zellij runs here.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const SESSION: &str = "ar1";
const FILE: &str = "alpha\nbeta\ngamma\ndelta\n";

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

/// The TOML inside the fenced block between `<!-- recipe:NAME -->` and
/// `<!-- /recipe:NAME -->` in `docs/configuration.md`.
fn recipe(name: &str) -> String {
    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/configuration.md"
    ));
    let doc = fs::read_to_string(path).unwrap();
    let open = format!("<!-- recipe:{name} -->");
    let close = format!("<!-- /recipe:{name} -->");
    let start = doc
        .find(&open)
        .unwrap_or_else(|| panic!("no `{open}` in docs/configuration.md"))
        + open.len();
    let end = start
        + doc[start..]
            .find(&close)
            .unwrap_or_else(|| panic!("no `{close}` in docs/configuration.md"));
    let block = &doc[start..end];
    let fence = block.find("```toml\n").expect("a toml block") + "```toml\n".len();
    let rest = &block[fence..];
    rest[..rest.find("```").expect("the block ends")].to_owned()
}

/// A private directory holding the runtime directory, the configuration,
/// the stub `zellij`, what it saw, and a working directory. Its name is
/// short because the server's socket lies under it, and macOS allows a
/// socket path of 103 bytes at most: under `ci`'s private temp directory
/// on a runner, `/private/var/folders/xx/<30>/T/xt-<8>/` is 68 bytes
/// before this directory's name and `/run/pathlamp/ar1.sock` is 22 after.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("ar-", "/run/pathlamp/ar1.sock");
        for sub in ["run", "config", "bin", "calls", "work"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("panes.json"), common::zellij_ten_panes()).unwrap();
        let scratch = Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        scratch.stub();
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn config_file(&self) -> PathBuf {
        self.path("config").join("config.toml")
    }

    /// `bin/zellij`: records its arguments and input in `calls/<n>`,
    /// and answers its pane list with `panes.json`.
    fn stub(&self) {
        let path = self.path("bin").join("zellij");
        let calls = self.path("calls");
        let list = common::zellij_list_answer(&self.path("panes.json"));
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n\
                 d='{calls}'\n\
                 n=$(( $(ls \"$d\" | wc -l) ))\n\
                 mkdir \"$d/$n.tmp\"\n\
                 for a in zellij \"$@\"; do printf '%s\\0' \"$a\"; done > \"$d/$n.tmp/args\"\n\
                 cat > \"$d/$n.tmp/input\"\n\
                 mv \"$d/$n.tmp\" \"$d/$n\"\n\
                 {list}\n\
                 exit 0\n",
                calls = calls.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The argument lists of the calls seen so far, in order, but the
    /// pane lists.
    fn seen(&self) -> Vec<Vec<String>> {
        let mut numbered: Vec<(usize, PathBuf)> = fs::read_dir(self.path("calls"))
            .unwrap()
            .filter_map(|entry| {
                let entry = entry.unwrap();
                Some((entry.file_name().to_str()?.parse().ok()?, entry.path()))
            })
            .collect();
        numbered.sort();
        numbered
            .into_iter()
            .map(|(_, dir)| {
                fs::read_to_string(dir.join("args"))
                    .unwrap()
                    .split_terminator('\0')
                    .map(str::to_owned)
                    .collect()
            })
            .filter(|argv: &Vec<String>| !common::is_zellij_list(argv))
            .collect()
    }

    fn seen_n(&self, n: usize) -> Vec<Vec<String>> {
        until(&format!("{n} calls"), || {
            let seen = self.seen();
            (seen.len() >= n).then_some(seen)
        })
    }

    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.root)
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.path("bin").display()),
            )
            .env("PATHLAMP_CONFIG", self.config_file())
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("TMUX")
            .env_remove("ZELLIJ")
            .env_remove("ZELLIJ_SESSION_NAME")
            .env_remove("ZELLIJ_PANE_ID")
            .current_dir(self.path("work"));
        command
    }

    /// `pathlamp run ARGS` against the configuration: its result, and
    /// what it said on standard error (the configuration's issues).
    fn run(&self, args: &[&str]) -> (Value, String) {
        let output = self
            .pathlamp(&["run"])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        (
            serde_json::from_slice(&output.stdout).unwrap(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// `user.send_pane tool=zellij pane=PANE`, as the reader types it
    /// before using the key.
    fn pane(&self, pane: &str) {
        self.call(&[
            "user.send_pane",
            "tool=zellij",
            &format!("pane={pane}"),
            "--wait",
        ]);
    }

    fn call(&self, args: &[&str]) -> Value {
        let output = self
            .pathlamp(&["ctl", "--session", SESSION])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

/// A running `serve --headless`; killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .pathlamp(&[
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "80x24",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(&stderr).unwrap())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("pathlamp")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept connections", || {
            let status = server.0.try_wait().unwrap();
            assert!(
                status.is_none(),
                "exited early ({status:?}); socket {} ({} bytes); stderr: {}",
                socket.display(),
                socket.as_os_str().len(),
                fs::read_to_string(&stderr).unwrap_or_default()
            );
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

/// Opens `main.rs` and selects its second and third lines; returns the
/// selected text and its first line, as `sel.get` has them.
fn select(scratch: &Scratch) -> (String, u64) {
    let file = scratch.path("work").join("main.rs");
    fs::write(&file, FILE).unwrap();
    scratch.call(&["doc.open", &format!("path={}", file.display())]);
    scratch.call(&[
        "sel.set",
        "--json",
        &json!({"range": {"start": {"offset": 6}, "end": {"offset": 17}}}).to_string(),
    ]);
    let got = scratch.call(&["sel.get"]);
    (
        got["text"].as_str().unwrap().to_owned(),
        got["range"]["start"]["line"].as_u64().unwrap(),
    )
}

fn pane_of(call: &[String]) -> &str {
    let at = call
        .iter()
        .position(|a| a == "--pane-id")
        .expect("--pane-id");
    &call[at + 1]
}

// Criterion 1: the recipe loads clean, holds no pane, and `user.send`
// offers zellij.

#[test]
fn the_recipe_loads_with_no_issue_holds_no_pane_and_user_send_lists_zellij() {
    let scratch = Scratch::new();
    let config = recipe("claude-code-config");
    for line in config.lines() {
        let key = line.trim_start().split([' ', '=']).next().unwrap_or("");
        assert!(
            !["pane", "pane_id", "match"].contains(&key),
            "the recipe names a pane: {line}"
        );
    }
    fs::write(scratch.config_file(), config).unwrap();
    let (discover, issues) = scratch.run(&["rpc.discover"]);
    assert_eq!(issues, "", "configuration issues");
    let methods = discover["methods"].as_array().unwrap();
    let send = methods.iter().find(|m| m["name"] == "user.send").unwrap();
    let target = send["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "target")
        .unwrap();
    let listed = target["schema"]["anyOf"][0]["enum"].clone();
    assert!(
        listed.as_array().unwrap().contains(&json!("zellij")),
        "{listed}"
    );
}

// Criteria 2 and 3: the body, and the Enter only with `submit = true`.

#[test]
fn a_send_delivers_the_rendered_refactor_text_as_one_body_and_no_enter() {
    let scratch = Scratch::new();
    let config = recipe("claude-code-config");
    fs::write(scratch.config_file(), &config).unwrap();
    let _server = Server::start(&scratch);
    scratch.pane("terminal_7");
    let (selection, line) = select(&scratch);
    scratch.call(&["user.send", "target=zellij", "template=refactor"]);
    // One blank line before the place (P119).
    let selection = selection.strip_suffix('\n').unwrap_or(&selection);
    let body = format!("Refactor this code:\n\n{selection}\n\nmain.rs:{line}");
    let seen = scratch.seen_n(1);
    std::thread::sleep(Duration::from_millis(300));
    let seen_all = scratch.seen();
    assert_eq!(seen, seen_all, "a call after the body, with submit off");
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0][..3], ["zellij", "action", "paste"], "{seen:?}");
    assert_eq!(seen[0].last().unwrap(), &body);
    assert_eq!(seen[0][seen[0].len() - 2], "--", "{seen:?}");
}

#[test]
fn with_submit_on_the_stub_sees_write_13_after_the_body() {
    let scratch = Scratch::new();
    let config = recipe("claude-code-config");
    assert!(config.contains("submit = false"), "{config}");
    fs::write(
        scratch.config_file(),
        config.replace("submit = false", "submit = true"),
    )
    .unwrap();
    let _server = Server::start(&scratch);
    scratch.pane("terminal_7");
    select(&scratch);
    scratch.call(&["user.send", "target=zellij", "template=refactor"]);
    let seen = scratch.seen_n(2);
    assert_eq!(seen[0][..3], ["zellij", "action", "paste"], "{seen:?}");
    assert_eq!(seen[1][..3], ["zellij", "action", "write"], "{seen:?}");
    assert_eq!(seen[1].last().unwrap(), "13", "{seen:?}");
}

// Criterion 4: the pane comes from `user.send_pane`, never the file, and
// no pane is an error.

/// The pane the stub sees for a send made after `user.send_pane` gave
/// `pane`.
fn pane_sent_to(pane: &str) -> String {
    let scratch = Scratch::new();
    fs::write(scratch.config_file(), recipe("claude-code-config")).unwrap();
    let _server = Server::start(&scratch);
    scratch.pane(pane);
    select(&scratch);
    scratch.call(&["user.send", "target=zellij"]);
    pane_of(&scratch.seen_n(1)[0]).to_owned()
}

#[test]
fn the_pane_user_send_pane_gives_is_the_pane_the_stub_sees() {
    assert_eq!(pane_sent_to("terminal_3"), "terminal_3");
    assert_eq!(pane_sent_to("terminal_9"), "terminal_9");
}

#[test]
fn without_user_send_pane_the_recipe_s_send_is_1004_and_the_stub_sees_nothing() {
    let scratch = Scratch::new();
    fs::write(scratch.config_file(), recipe("claude-code-config")).unwrap();
    let _server = Server::start(&scratch);
    select(&scratch);
    let output = scratch
        .pathlamp(&["ctl", "--session", SESSION])
        .args(["user.send", "target=zellij", "template=refactor"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "send.no_target", "{error}");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(scratch.seen(), Vec::<Vec<String>>::new());
}

#[test]
fn the_documentation_shows_user_send_pane_before_the_key_and_says_no_pane_is_an_error() {
    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/configuration.md"
    ));
    let doc = fs::read_to_string(path).unwrap();
    let start = doc.find("### Sending to Claude Code").expect("the section");
    let section = &doc[start..];
    let section = &section[..section[3..].find("\n##").map_or(section.len(), |i| i + 3)];
    let pane = section.find("user.send_pane").expect("user.send_pane");
    let key = section.find("recipe:claude-code-key").expect("the key");
    assert!(pane < key, "user.send_pane comes before the key");
    assert!(section.contains("no pane"), "no pane is an error");
}

// Criterion 5: the key.

#[test]
fn the_documented_key_binds_the_send_to_an_unmodified_key_in_the_document_context() {
    let scratch = Scratch::new();
    fs::write(scratch.config_file(), recipe("claude-code-key")).unwrap();
    let (effective, issues) = scratch.run(&["keys.effective", "context=document"]);
    assert_eq!(issues, "", "configuration issues");
    let bound: Vec<&Value> = effective["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["command"] == "user.send target=zellij template=refactor")
        .collect();
    assert_eq!(bound.len(), 1, "{effective}");
    assert_eq!(bound[0]["origin"], "user", "{bound:?}");
    assert_eq!(bound[0]["context"], "document", "{bound:?}");
    let keys = bound[0]["keys"].as_str().unwrap();
    for word in keys.split(' ') {
        assert!(
            !["C-", "A-", "M-", "S-", "Ctrl", "Alt", "Cmd", "Super"]
                .iter()
                .any(|m| word.starts_with(m) && word.len() > m.len() || word.contains('+')),
            "{keys:?} has a modified key"
        );
    }
}
