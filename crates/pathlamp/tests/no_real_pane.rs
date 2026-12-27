//! A test that starts the program reaches no pane somebody works in
//! (release 5, tests-reach-no-real-pane): the shared helpers of `common`
//! take the names of zellij's, tmux's and kitty's panes and sockets out
//! of the environment, and every test that starts the program goes
//! through them, or through the terminal harness, which inherits nothing
//! (`the_child_sees_exactly_the_documented_environment` of
//! `pathlamp-ptytest`).
//!
//! What the helpers do is seen from a process of its own, this test
//! program run again with invented names set and stand-ins for the three
//! programs first on `PATH`. No real one is started here.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_NO_REAL_PANE";

/// The names of a pane in zellij and what a shell in it may have
/// besides, all invented.
const IN_ZELLIJ: [(&str, &str); 5] = [
    ("ZELLIJ", "0"),
    ("ZELLIJ_SESSION_NAME", "no-such-session"),
    ("ZELLIJ_PANE_ID", "3"),
    ("ZELLIJ_SOCKET_DIR", "/nonexistent/zellij"),
    ("ZELLIJ_OF_THE_FUTURE", "1"),
];

const IN_TMUX: [(&str, &str); 4] = [
    ("TMUX", "/nonexistent/tmux,1,0"),
    ("TMUX_PANE", "%1"),
    ("TMUX_TMPDIR", "/nonexistent"),
    ("TMUX_OF_THE_FUTURE", "1"),
];

const IN_KITTY: [(&str, &str); 3] = [
    ("KITTY_LISTEN_ON", "unix:/nonexistent/kitty"),
    ("KITTY_WINDOW_ID", "1"),
    ("KITTY_OF_THE_FUTURE", "1"),
];

/// Runs `body`, the test `name`, in a process of its own that has the
/// variables `names` and stand-ins for `zellij`, `tmux` and `kitten`
/// first on its `PATH`.
fn from_a_pane(name: &str, names: &[(&str, &str)], body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-nrp-")
        .tempdir()
        .unwrap();
    let scratch = Scratch {
        dir: fs::canonicalize(temp.path()).unwrap(),
    };
    scratch.stand_ins();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env_clear()
        .env(SCRATCH, &scratch.dir)
        .env("HOME", &scratch.dir)
        .env("PATH", scratch.search_path())
        .envs(names.iter().copied())
        .output()
        .unwrap();
    let stdout = text(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{}",
        text(&output.stderr)
    );
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn search_path(&self) -> String {
        format!("{}:/usr/bin:/bin", self.dir.join("bin").display())
    }

    /// Stand-ins that write down their arguments and list no pane.
    fn stand_ins(&self) {
        fs::create_dir(self.dir.join("bin")).unwrap();
        for program in ["zellij", "tmux", "kitten"] {
            let path = self.dir.join("bin").join(program);
            let calls = self.dir.join("calls");
            fs::write(
                &path,
                format!(
                    "#!/bin/sh\necho {program} \"$1 $2\" >> '{}'\n\
                     if [ {program} = zellij ]; then echo '[]'; fi\n",
                    calls.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    /// The calls of the stand-ins since the last time, one a line.
    fn calls(&self) -> String {
        let calls = self.dir.join("calls");
        let seen = fs::read_to_string(&calls).unwrap_or_default();
        let _ = fs::remove_file(calls);
        seen
    }

    /// `pathlamp run ARGS --wait` as the tests start it.
    fn run(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .arg("run")
            .args(args)
            .arg("--wait")
            .current_dir(&self.dir)
            .stdin(Stdio::null());
        command
    }
}

/// The error a failed `pathlamp run` printed.
fn error_kind(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    error["data"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn a_program_started_by_the_shared_helpers_gets_no_name_of_a_pane() {
    let names: Vec<_> = [&IN_ZELLIJ[..], &IN_TMUX, &IN_KITTY].concat();
    from_a_pane(
        "a_program_started_by_the_shared_helpers_gets_no_name_of_a_pane",
        &names,
        |_| {
            let mut isolated = Command::new("env");
            common::isolate(&mut isolated);
            for mut command in [isolated, common::command("env")] {
                let environment = text(&command.output().unwrap().stdout);
                assert!(environment.contains("HOME="), "{environment}");
                let reached: Vec<&str> = environment
                    .lines()
                    .filter(|line| {
                        ["ZELLIJ", "TMUX", "KITTY_"]
                            .iter()
                            .any(|family| line.starts_with(family))
                    })
                    .collect();
                assert_eq!(reached, Vec::<&str>::new());
            }
        },
    );
}

#[test]
fn the_program_started_from_a_zellij_pane_does_not_call_zellij() {
    from_a_pane(
        "the_program_started_from_a_zellij_pane_does_not_call_zellij",
        &IN_ZELLIJ,
        |scratch| {
            let output = scratch.run(&["user.send_panes"]).output().unwrap();
            assert_eq!(scratch.calls(), "", "{output:?}");
            assert_eq!(error_kind(&output), "send.no_pane_list");
        },
    );
}

#[test]
fn the_program_started_from_a_tmux_pane_does_not_call_tmux() {
    from_a_pane(
        "the_program_started_from_a_tmux_pane_does_not_call_tmux",
        &IN_TMUX,
        |scratch| {
            let output = scratch.run(&["user.send_panes"]).output().unwrap();
            assert_eq!(scratch.calls(), "", "{output:?}");
            assert_eq!(error_kind(&output), "send.no_pane_list");
        },
    );
}

#[test]
fn the_program_started_from_a_kitty_window_does_not_call_kitten() {
    from_a_pane(
        "the_program_started_from_a_kitty_window_does_not_call_kitten",
        &IN_KITTY,
        |scratch| {
            let output = scratch
                .run(&["user.send_kitty", "text=hi", "pane=1"])
                .output()
                .unwrap();
            assert_eq!(scratch.calls(), "", "{output:?}");
            assert_eq!(error_kind(&output), "send.kitty_no_socket");
        },
    );
}

/// A test of sending names its pane itself, after the helper; that name
/// stays. It is also the control of the tests above: the stand-ins are
/// what the program calls.
#[test]
fn a_test_that_names_a_pane_itself_reaches_the_stand_in() {
    from_a_pane(
        "a_test_that_names_a_pane_itself_reaches_the_stand_in",
        &[],
        |scratch| {
            for ((name, value), args, call) in [
                (
                    IN_ZELLIJ[0],
                    &["user.send_panes"][..],
                    "zellij action list-panes\n",
                ),
                (IN_TMUX[0], &["user.send_panes"], "tmux list-panes -s\n"),
                (
                    IN_KITTY[0],
                    &["user.send_kitty", "text=hi", "pane=1"],
                    "kitten @ send-text\n",
                ),
            ] {
                let output = scratch.run(args).env(name, value).output().unwrap();
                assert_eq!(scratch.calls(), call, "{name}: {output:?}");
            }
        },
    );
}

/// The programs a test may start with a `Command` of its own: they start
/// nothing else, so not the program either. `git` is the tests' own
/// repositories.
const TOOLS: [&str; 9] = [
    "ps", "pgrep", "mkfifo", "kill", "true", "git", "jq", "hostname", "man",
];

/// The other files with a `Command` of their own, each with what it
/// starts. Before a file joins them: can what it starts be the program,
/// with the environment of whoever runs the tests? Then it goes through
/// `common::pathlamp`, `common::command` or `common::isolate` instead.
const STARTERS: [(&str, &str); 7] = [
    (
        "build_commit.rs",
        "cargo, and the program it built for its version",
    ),
    ("common/mod.rs", "the program: the shared helpers"),
    ("external_policy_pin.rs", "its spies"),
    (
        "man_and_completions.rs",
        "shells that read a completion script",
    ),
    ("mux_smoke.rs", "tmux and zellij, by a socket of its own"),
    ("no_real_pane.rs", "itself, and `env`"),
    ("server_dies_with_test.rs", "itself"),
];

/// The test files, by their path from the tests' directory, in order,
/// with their text, but those that are for Windows only.
fn test_files() -> Vec<(String, String)> {
    fn read(dir: &Path, below: &str, files: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = format!("{below}{}", path.file_name().unwrap().to_str().unwrap());
            if path.is_dir() {
                read(&path, &format!("{name}/"), files);
            } else if name.ends_with(".rs") {
                files.push((name, fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let mut files = Vec::new();
    read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
        "",
        &mut files,
    );
    files.retain(|(name, text)| {
        !text.lines().any(|line| line == "#![cfg(windows)]") && name != "pseudo_console/mod.rs"
    });
    files.sort();
    assert!(files.len() > 100, "the tests are read: {}", files.len());
    files
}

/// The files whose code starts a program with a `Command` of its own,
/// but for one of [`TOOLS`].
fn starters(files: &[(String, String)]) -> Vec<&str> {
    let starts = |line: &str| {
        !line.trim_start().starts_with("//")
            && line.split("Command::new(").skip(1).any(|argument| {
                !TOOLS
                    .iter()
                    .any(|tool| argument.starts_with(&format!("\"{tool}\")")))
            })
    };
    files
        .iter()
        .filter(|(_, text)| text.lines().any(starts))
        .map(|(name, _)| name.as_str())
        .collect()
}

#[test]
fn every_test_starts_the_program_through_a_shared_helper() {
    let listed: Vec<&str> = STARTERS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        starters(&test_files()),
        listed,
        "left: the files with a `Command` of their own; right: the ones looked at"
    );
}

#[test]
fn the_check_sees_a_command_of_its_own_and_not_a_tool_or_a_comment() {
    let file = |name: &str, text: &str| (name.to_owned(), text.to_owned());
    let files = [
        file(
            "binary.rs",
            "let c = Command::new(env!(\"CARGO_BIN_EXE_pathlamp\"));",
        ),
        file("comment.rs", "// Command::new(program)"),
        file("helper.rs", "let c = common::command(\"bash\");"),
        file("shell.rs", "    std::process::Command::new(\"setsid\")"),
        file("split.rs", "Command::new(\n    program,\n)"),
        file("tool.rs", "Command::new(\"mkfifo\").arg(&pipe)"),
        file("two.rs", "(Command::new(\"ps\"), Command::new(\"psql\"))"),
    ];
    assert_eq!(
        starters(&files),
        ["binary.rs", "shell.rs", "split.rs", "two.rs"]
    );
}
