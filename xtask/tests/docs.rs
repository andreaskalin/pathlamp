//! `xtask docs` against the real `pathlamp` binary, writing into a
//! scratch root so the committed files are never touched.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use serde_json::Value;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// The debug `pathlamp` binary next to the test executables, built once.
fn pathlamp() -> &'static Path {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let built = Command::new(cargo)
            .args(["build", "-p", "pathlamp"])
            .current_dir(workspace())
            .status()
            .unwrap();
        assert!(built.success());
        let exe = std::env::current_exe().unwrap();
        exe.parent().unwrap().parent().unwrap().join("pathlamp")
    })
}

struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new(name: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("xtask-docs-{name}-"))
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        fs::create_dir_all(dir.join("docs")).unwrap();
        Scratch(tmp)
    }

    fn xtask(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("docs")
            .args(args)
            .arg("--root")
            .arg(self.0.path())
            .arg("--bin")
            .arg(pathlamp())
            .output()
            .unwrap()
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.path().join("docs").join(name)).unwrap()
    }
}

/// Runs the binary the way the generator should: an empty configuration.
fn run_pathlamp(args: &[&str]) -> String {
    let tmp = tempfile::Builder::new()
        .prefix("xtask-docs-cfg-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().to_path_buf();
    let config = dir.join("empty.toml");
    fs::write(&config, "").unwrap();
    let out = Command::new(pathlamp())
        .arg("--config")
        .arg(&config)
        .arg("run")
        .args(args)
        .env_remove("PATHLAMP")
        .env_remove("PATHLAMP_CONFIG")
        .env_remove("PATHLAMP_SOCKET")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_commands_file_lists_exactly_the_commands_rpc_discover_reports() {
    let scratch = Scratch::new("names");
    let out = scratch.xtask(&[]);
    assert!(out.status.success(), "{out:?}");
    let discovery: Value = serde_json::from_str(&run_pathlamp(&["rpc.discover"])).unwrap();
    let expected: BTreeSet<String> = discovery["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_string())
        .collect();
    let text = scratch.read("commands.md");
    let listed: BTreeSet<String> = text
        .lines()
        .filter_map(|l| l.strip_prefix("### `")?.strip_suffix('`'))
        .map(String::from)
        .collect();
    assert!(expected.len() > 50);
    assert_eq!(listed, expected);
}

#[test]
fn the_keys_file_holds_the_table_keys_effective_returns() {
    let scratch = Scratch::new("keys");
    assert!(scratch.xtask(&[]).status.success());
    let reply: Value = serde_json::from_str(&run_pathlamp(&[
        "keys.effective",
        "format=markdown",
        "context=toc",
        "--keys",
        "vi",
    ]))
    .unwrap();
    let markdown = reply["markdown"].as_str().unwrap();
    let table = &markdown[markdown.find("| Keys").unwrap()..];
    let text = scratch.read("keys.md");
    assert!(text.contains(table), "the toc table of vi is in keys.md");
    for profile in ["vi", "emacs", "less"] {
        assert!(text.contains(&format!("\n## {profile}\n")), "{profile}");
    }
}

#[test]
fn check_passes_on_fresh_files_and_fails_with_a_diff_after_an_edit() {
    let scratch = Scratch::new("check");
    assert!(scratch.xtask(&[]).status.success());
    let fresh = scratch.xtask(&["--check"]);
    assert!(fresh.status.success(), "{fresh:?}");

    let path = scratch.0.path().join("docs/commands.md");
    let edited = fs::read_to_string(&path)
        .unwrap()
        .replacen("Layer:", "Lair:", 1);
    fs::write(&path, edited).unwrap();
    let stale = scratch.xtask(&["--check"]);
    assert!(!stale.status.success());
    let text = String::from_utf8_lossy(&stale.stdout).into_owned()
        + &String::from_utf8_lossy(&stale.stderr);
    assert!(
        text.contains("-Lair:") || text.contains("+Layer:"),
        "{text}"
    );
    assert!(text.contains("commands.md"), "{text}");
}

#[test]
fn check_fails_when_a_file_is_missing() {
    let scratch = Scratch::new("missing");
    assert!(!scratch.xtask(&["--check"]).status.success());
}

#[test]
fn the_files_have_no_absolute_path_and_no_declared_user_command() {
    let scratch = Scratch::new("clean");
    assert!(scratch.xtask(&[]).status.success());
    for name in ["commands.md", "keys.md"] {
        let text = scratch.read(name);
        assert!(!text.contains(scratch.0.path().to_str().unwrap()), "{name}");
        assert!(!text.contains(workspace().to_str().unwrap()), "{name}");
        assert!(!text.contains("/home/"), "{name}");
        // The shipped `user.*` commands are listed; a reader's own are not.
        for heading in text.lines().filter(|l| l.starts_with("### `user.")) {
            assert!(
                [
                    "### `user.changes`",
                    "### `user.follow`",
                    "### `user.open_editor`",
                    "### `user.open_with`",
                    "### `user.send`",
                    "### `user.send_kitty`",
                    "### `user.send_pane`",
                    "### `user.send_panes`",
                    "### `user.send_tmux`",
                    "### `user.send_wezterm`",
                    "### `user.send_zellij`",
                ]
                .contains(&heading),
                "{name}: a user command: {heading}"
            );
        }
    }
}

#[test]
fn two_runs_give_the_same_bytes() {
    let (a, b) = (Scratch::new("one"), Scratch::new("two"));
    assert!(a.xtask(&[]).status.success());
    assert!(b.xtask(&[]).status.success());
    for name in ["commands.md", "keys.md"] {
        assert_eq!(a.read(name), b.read(name), "{name}");
    }
}
