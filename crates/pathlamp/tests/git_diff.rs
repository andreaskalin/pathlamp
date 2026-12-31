//! `git.diff` as a black box: `pathlamp run --wait`, and `pathlamp ctl`
//! against a headless session over its socket, over repositories built
//! with the real `git` (the core tests' `git_support`). Here the test
//! sets the child's environment: a home of its own (so the reader's
//! `~/.gitconfig` is not read, or a hostile one is), an empty `PATH`,
//! and a fake `git` first on `PATH` that records how it was called.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use git_support::{ESCAPE_LINE, Repo, clear_git_variables};
use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// `notes.txt` as committed.
const NOTES: &[u8] = b"one\ntwo\nthree\nfour\n";

/// A repository with `notes.txt` and `old.rs` committed, with beside it
/// a home, a runtime directory, a directory that is in no repository
/// and a `bin` for fake programs. Nothing is changed yet.
struct Sandbox {
    repo: Repo,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let mut repo = Repo::new(name);
        common::assert_fits(repo.base(), "/run/pathlamp/t1.sock");
        repo.write("notes.txt", NOTES);
        let old: String = (1..=10).map(|n| format!("fn f{n}() {{}}\n")).collect();
        repo.write("old.rs", old.as_bytes());
        repo.commit("Add files");
        for sub in ["home", "run", "elsewhere", "bin"] {
            fs::create_dir_all(repo.base().join(sub)).unwrap();
        }
        Sandbox { repo }
    }

    /// `two` changed to `2` in `notes.txt`, in the work tree only.
    fn one_change(&self) {
        self.repo.write("notes.txt", b"one\n2\nthree\nfour\n");
    }

    fn base(&self) -> &Path {
        self.repo.base()
    }

    fn root(&self) -> PathBuf {
        self.repo.root()
    }

    fn elsewhere(&self) -> PathBuf {
        self.base().join("elsewhere")
    }

    fn home(&self) -> PathBuf {
        self.base().join("home")
    }

    /// `pathlamp ARGS` in `dir`, with the sandbox's home and runtime
    /// directory, and git's own variables cleared so that the home's
    /// `.gitconfig` is the one git reads.
    fn pathlamp(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        clear_git_variables(&mut command);
        command
            .args(args)
            .current_dir(dir)
            .env("HOME", self.home())
            .env("XDG_RUNTIME_DIR", self.base().join("run"))
            .env("XDG_CACHE_HOME", self.base().join("cache"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("PATHLAMP")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// `pathlamp run ARGS` in the repository's work tree.
    fn run(&self, args: &[&str]) -> Output {
        let mut all = vec!["run"];
        all.extend(args);
        self.pathlamp(&self.root(), &all).output().unwrap()
    }

    /// `pathlamp ctl --session t1 ARGS`.
    fn ctl(&self, args: &[&str]) -> Output {
        let mut all = vec!["ctl", "--session", "t1"];
        all.extend(args);
        self.pathlamp(&self.elsewhere(), &all).output().unwrap()
    }

    /// An executable `bin/<name>` that touches `<name>.ran` and prints
    /// its input, or the file it is given; its absolute path.
    fn marker(&self, name: &str) -> String {
        let program = self.base().join("bin").join(name);
        fs::write(
            &program,
            format!(
                "#!/bin/sh\ntouch '{}'\ncat \"$@\"\n",
                self.base().join(format!("{name}.ran")).display()
            ),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program.display().to_string()
    }

    fn ran(&self, marker: &str) -> bool {
        self.base().join(format!("{marker}.ran")).exists()
    }

    /// The `HOME/.gitconfig` of a reader who wants colour, a pager, an
    /// external diff and a textconv filter for `.txt` files (named in
    /// the repository's `.gitattributes`); each program writes a marker
    /// file if it ever runs.
    fn hostile_gitconfig(&self) {
        let pager = self.marker("pager");
        let external = self.marker("external-diff");
        let textconv = self.marker("textconv");
        fs::write(
            self.home().join(".gitconfig"),
            format!(
                "[color]\n\tui = always\n\tdiff = always\n[core]\n\tpager = {pager}\n\
                 [diff]\n\texternal = {external}\n\
                 [diff \"hostile\"]\n\ttextconv = {textconv}\n"
            ),
        )
        .unwrap();
        self.repo.write(".gitattributes", b"*.txt diff=hostile\n");
    }

    /// A fake `bin/git` that appends its arguments, one a line, and a
    /// line `--end--` after them to `git.calls`, then runs the real git.
    fn fake_git(&self) {
        let real = real_git();
        let base = self.base().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             {{ for a in \"$@\"; do printf '%s\\n' \"$a\"; done; echo --end--; }} >> '{base}/git.calls'\n\
             exec '{real}' \"$@\"\n",
            real = real.display()
        );
        let program = self.base().join("bin/git");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The argument lists the fake git was called with, in order.
    fn git_calls(&self) -> Vec<Vec<String>> {
        let text = fs::read_to_string(self.base().join("git.calls")).unwrap_or_default();
        let mut calls = Vec::new();
        let mut call = Vec::new();
        for line in text.lines() {
            if line == "--end--" {
                calls.push(std::mem::take(&mut call));
            } else {
                call.push(line.to_owned());
            }
        }
        calls
    }

    /// `PATH` with the sandbox's `bin` first.
    fn path_with_fakes(&self) -> String {
        format!(
            "{}:{}",
            self.base().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        )
    }

    /// What `git diff HEAD -- <relative>` prints with no configuration.
    fn plain_diff(&self, relative: &str) -> String {
        String::from_utf8(self.repo.git_bytes(&["diff", "HEAD", "--", relative])).unwrap()
    }
}

/// The real `git` on this process's `PATH`.
fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|candidate| candidate.is_file())
        .expect("git on PATH")
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(bytes)))
}

/// The result an `Output` printed, which must have succeeded.
fn result(output: &Output) -> Value {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    json_of(&output.stdout)
}

/// The error an `Output` printed, which must have failed with exit 1.
fn error(output: &Output) -> Value {
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout {} stderr {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    json_of(&output.stderr)
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A running `serve --headless --session t1`, killed on drop.
struct Server(Child);

impl Server {
    /// Started in the repository's work tree, 100 columns wide.
    fn start(sandbox: &Sandbox) -> Server {
        let stderr = sandbox.base().join("server.stderr");
        let mut command = sandbox.pathlamp(
            &sandbox.root(),
            &["serve", "--headless", "--session", "t1", "--size", "100x24"],
        );
        command
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr));
        let mut server = Server(command.spawn().unwrap());
        let socket = sandbox.base().join("run/pathlamp/t1.sock");
        until("the socket to accept connections", || {
            common::assert_running(&mut server.0, &socket, &stderr);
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

fn diff_id(path: &str) -> String {
    format!("git:diff:{path}")
}

/// The class of each block's last span in the current document of the
/// server: a hunk line's code class, or `diff.meta` or `diff.hunk`.
fn classes(sandbox: &Sandbox) -> Vec<String> {
    blocks(sandbox)
        .iter()
        .map(|spans| spans.last().map(|s| s.1.clone()).unwrap_or_default())
        .collect()
}

/// Each block's spans as (text, class), in the current document of the
/// server.
fn blocks(sandbox: &Sandbox) -> Vec<Vec<(String, String)>> {
    result(&sandbox.ctl(&["doc.blocks"]))["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|block| {
            block["spans"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|span| {
                    (
                        span["text"].as_str().unwrap_or_default().to_owned(),
                        span["class"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect()
        })
        .collect()
}

/// The code of every hunk line classed `class`, in the current document
/// of the server.
fn code(sandbox: &Sandbox, class: &str) -> Vec<String> {
    blocks(sandbox)
        .into_iter()
        .filter(|spans| spans.len() == 2 && spans[1].1 == class)
        .map(|spans| spans[1].0.clone())
        .collect()
}

// Criterion 1: `pathlamp run git.diff path=<file> --wait`, and the
// document through `pathlamp ctl`.

#[test]
fn run_wait_returns_the_info_of_the_diff_document() {
    let sandbox = Sandbox::new("bin-run");
    sandbox.one_change();
    let file = sandbox.repo.path("notes.txt");
    let result = result(&sandbox.run(&["git.diff", &format!("path={file}"), "--wait"]));
    assert_eq!(result["path"], diff_id(&file), "{result}");
    assert_eq!(result["kind"], "diff", "{result}");
    assert_eq!(
        result["blocks"],
        sandbox.plain_diff("notes.txt").lines().count(),
        "a block per line of git's diff: {result}"
    );
    assert_eq!(result.get("old_path"), None, "{result}");
    assert_ne!(result.get("truncated"), Some(&json!(true)), "{result}");
}

#[test]
fn run_wait_with_a_relative_path_diffs_that_file_of_the_work_tree() {
    let sandbox = Sandbox::new("bin-relative");
    sandbox.one_change();
    let result = result(&sandbox.run(&["git.diff", "path=notes.txt", "--wait"]));
    assert_eq!(
        result["path"],
        diff_id(&sandbox.repo.path("notes.txt")),
        "{result}"
    );
}

#[test]
fn ctl_wait_makes_the_diff_current_with_one_hunk_and_its_lines_classed() {
    let sandbox = Sandbox::new("bin-ctl");
    sandbox.one_change();
    let file = sandbox.repo.path("notes.txt");
    let _server = Server::start(&sandbox);
    let shown = result(&sandbox.ctl(&["git.diff", &format!("path={file}"), "--wait"]));
    assert_eq!(shown["path"], diff_id(&file), "{shown}");
    let info = result(&sandbox.ctl(&["doc.info"]));
    assert_eq!(info["path"], diff_id(&file), "{info}");
    assert_eq!(info["kind"], "diff", "{info}");
    let classes = classes(&sandbox);
    assert_eq!(
        classes.iter().filter(|c| *c == "diff.hunk").count(),
        1,
        "{classes:?}"
    );
    assert_eq!(code(&sandbox, "diff.added"), ["2"]);
    assert_eq!(code(&sandbox, "diff.removed"), ["two"]);
    let markers: Vec<(String, String)> = blocks(&sandbox)
        .into_iter()
        .filter(|spans| spans.len() == 2)
        .map(|spans| spans[0].clone())
        .collect();
    let pair = |t: &str, c: &str| (t.to_owned(), c.to_owned());
    assert_eq!(
        markers,
        [
            pair(" ", "diff.context.marker"),
            pair("-", "diff.removed.marker"),
            pair("+", "diff.added.marker"),
            pair(" ", "diff.context.marker"),
            pair(" ", "diff.context.marker"),
        ]
    );
    // The text is git's own diff, with no configuration.
    let text = result(&sandbox.ctl(&["doc.text", &format!("path={}", diff_id(&file))]));
    assert_eq!(
        text["text"].as_str().unwrap().trim_end_matches('\n'),
        sandbox.plain_diff("notes.txt").trim_end_matches('\n')
    );
}

#[test]
fn ctl_without_a_path_diffs_the_current_file_and_then_that_diff_s_file_again() {
    let sandbox = Sandbox::new("bin-again");
    sandbox.one_change();
    let file = sandbox.repo.path("notes.txt");
    let _server = Server::start(&sandbox);
    result(&sandbox.ctl(&["doc.open", &format!("path={file}")]));
    let first = result(&sandbox.ctl(&["git.diff", "--wait"]));
    assert_eq!(first["path"], diff_id(&file), "{first}");
    assert_eq!(code(&sandbox, "diff.added"), ["2"]);
    sandbox
        .repo
        .write("notes.txt", b"one\n2\nthree\nfour\nfive\n");
    let again = result(&sandbox.ctl(&["git.diff", "--wait"]));
    assert_eq!(again["path"], diff_id(&file), "{again}");
    assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], diff_id(&file));
    assert_eq!(code(&sandbox, "diff.added"), ["2", "five"]);
    let list = result(&sandbox.ctl(&["doc.list"]));
    let paths: Vec<&str> = list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect();
    let id = diff_id(&file);
    assert_eq!(paths.iter().filter(|p| **p == id).count(), 1, "{paths:?}");
}

#[test]
fn with_a_hostile_gitconfig_the_diff_is_plain_and_no_configured_program_runs() {
    let sandbox = Sandbox::new("bin-hostile");
    sandbox.hostile_gitconfig();
    sandbox.one_change();
    let file = sandbox.repo.path("notes.txt");
    let _server = Server::start(&sandbox);
    result(&sandbox.ctl(&["git.diff", &format!("path={file}"), "--wait"]));
    let text = result(&sandbox.ctl(&["doc.text", &format!("path={}", diff_id(&file))]));
    let text = text["text"].as_str().unwrap().to_owned();
    assert_eq!(
        text.trim_end_matches('\n'),
        sandbox.plain_diff("notes.txt").trim_end_matches('\n')
    );
    assert!(!text.contains("^["), "colour in {text:?}");
    assert_eq!(code(&sandbox, "diff.added"), ["2"]);
    assert!(!sandbox.ran("pager"), "the configured pager ran");
    assert!(!sandbox.ran("external-diff"), "the external diff ran");
    assert!(!sandbox.ran("textconv"), "the textconv filter ran");
}

// Criterion 4, through the binary: the calls git gets for a rename and
// for an untracked file.

#[test]
fn a_rename_is_diffed_with_rename_detection_naming_the_old_path_then_the_new() {
    let sandbox = Sandbox::new("bin-rename");
    sandbox.repo.git(&["mv", "old.rs", "new.rs"]);
    let new: String = (1..=10)
        .map(|n| format!("fn f{n}() {{}}\n"))
        .collect::<String>()
        .replace("fn f5() {}", "fn five() {}");
    sandbox.repo.write("new.rs", new.as_bytes());
    sandbox.fake_git();
    let file = sandbox.repo.path("new.rs");
    let mut command = sandbox.pathlamp(
        &sandbox.root(),
        &["run", "git.diff", &format!("path={file}"), "--wait"],
    );
    command.env("PATH", sandbox.path_with_fakes());
    let shown = result(&command.output().unwrap());
    assert_eq!(shown["path"], diff_id(&file), "{shown}");
    assert_eq!(shown["old_path"], sandbox.repo.path("old.rs"), "{shown}");

    let calls = sandbox.git_calls();
    let diff = calls
        .iter()
        .find(|args| args.iter().any(|a| a == "diff"))
        .unwrap_or_else(|| panic!("no diff call in {calls:?}"));
    let at = diff.iter().position(|a| a == "diff").unwrap();
    let dash = diff.iter().position(|a| a == "--").unwrap();
    assert_eq!(
        diff[at..dash],
        [
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
            "-M",
            "--patch-with-raw",
            "-z",
            "HEAD"
        ],
        "{diff:?}"
    );
    let paths = &diff[dash + 1..];
    assert_eq!(paths.len(), 2, "{diff:?}");
    assert!(paths[0].ends_with("old.rs"), "{diff:?}");
    assert!(paths[1].ends_with("new.rs"), "{diff:?}");
    // The status of the work tree comes first: it is what names the old
    // path.
    let status = calls
        .iter()
        .position(|args| args.iter().any(|a| a == "status"))
        .unwrap_or_else(|| panic!("no status call in {calls:?}"));
    let diffed = calls.iter().position(|args| args == diff).unwrap();
    assert!(status < diffed, "{calls:?}");
    let global = &diff[..at];
    assert!(global.contains(&"--no-pager".to_owned()), "{diff:?}");
}

#[test]
fn an_untracked_file_is_shown_added_without_a_diff_call() {
    let sandbox = Sandbox::new("bin-untracked");
    sandbox.repo.write("fresh.txt", b"alpha\nbeta\n");
    sandbox.fake_git();
    let file = sandbox.repo.path("fresh.txt");
    let _server = {
        let stderr = sandbox.base().join("server.stderr");
        let mut command = sandbox.pathlamp(
            &sandbox.root(),
            &["serve", "--headless", "--session", "t1", "--size", "100x24"],
        );
        command
            .env("PATH", sandbox.path_with_fakes())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr));
        let mut server = Server(command.spawn().unwrap());
        let socket = sandbox.base().join("run/pathlamp/t1.sock");
        until("the socket to accept connections", || {
            common::assert_running(&mut server.0, &socket, &stderr);
            Stream::connect(&socket).ok()
        });
        server
    };
    let shown = result(&sandbox.ctl(&["git.diff", &format!("path={file}"), "--wait"]));
    assert_eq!(shown["path"], diff_id(&file), "{shown}");
    assert_eq!(code(&sandbox, "diff.added"), ["alpha", "beta"]);
    assert!(code(&sandbox, "diff.removed").is_empty());
    let calls = sandbox.git_calls();
    assert!(
        calls.iter().any(|args| args.iter().any(|a| a == "status")),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|args| args.iter().any(|a| a == "diff")),
        "{calls:?}"
    );
}

// The errors, through the binary.

#[test]
fn outside_a_repository_it_is_1004_not_a_repository() {
    let sandbox = Sandbox::new("bin-outside");
    let file = sandbox.elsewhere().join("loose.txt");
    fs::write(&file, "loose\n").unwrap();
    let output = sandbox
        .pathlamp(
            &sandbox.elsewhere(),
            &["run", "git.diff", "path=loose.txt", "--wait"],
        )
        .output()
        .unwrap();
    let error = error(&output);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
    assert_eq!(error["data"]["reason"], "not_a_repository", "{error}");
}

#[test]
fn with_no_git_on_path_it_is_1004_missing() {
    let sandbox = Sandbox::new("bin-missing");
    sandbox.one_change();
    let mut command = sandbox.pathlamp(
        &sandbox.root(),
        &["run", "git.diff", "path=notes.txt", "--wait"],
    );
    command.env("PATH", "");
    let error = error(&command.output().unwrap());
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
    assert_eq!(error["data"]["reason"], "missing", "{error}");
}

// Criterion 5, through the binary: the JSON a client gets never carries
// the raw ESC byte of an added line.

#[test]
fn the_json_of_the_result_and_of_doc_text_has_no_esc_byte() {
    let sandbox = Sandbox::new("bin-esc");
    let mut text = NOTES.to_vec();
    text.extend_from_slice(ESCAPE_LINE);
    sandbox.repo.write("notes.txt", &text);
    let file = sandbox.repo.path("notes.txt");
    let _server = Server::start(&sandbox);
    let output = sandbox.ctl(&["git.diff", &format!("path={file}"), "--wait"]);
    assert!(!output.stdout.contains(&0x1b), "raw ESC in the result");
    result(&output);
    let output = sandbox.ctl(&["doc.text", &format!("path={}", diff_id(&file))]);
    assert!(!output.stdout.contains(&0x1b), "raw ESC in doc.text's JSON");
    let text = result(&output)["text"].as_str().unwrap().to_owned();
    assert!(
        text.lines().any(|l| l == "+red ^[[31mALERT^[[0m done"),
        "{text}"
    );
    let output = sandbox.ctl(&["view.render"]);
    assert!(
        !output.stdout.contains(&0x1b),
        "raw ESC in view.render's JSON"
    );
}

// hunk-navigation, its last criterion: `pathlamp ctl view.goto
// target=hunk direction=next` against a running session with a diff
// open moves the cursor to the next hunk's `@@` line.

#[test]
fn ctl_view_goto_target_hunk_moves_the_cursor_to_the_next_hunk_s_at_at_line() {
    let mut sandbox = Sandbox::new("bin-hunk");
    let long: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    sandbox.repo.write("long.txt", long.as_bytes());
    sandbox.repo.commit("Add long");
    let changed = long
        .replace("line 5\n", "line five\n")
        .replace("line 30\n", "line thirty\n")
        .replace("line 55\n", "line fifty-five\n");
    sandbox.repo.write("long.txt", changed.as_bytes());
    let file = sandbox.repo.path("long.txt");
    let _server = Server::start(&sandbox);
    result(&sandbox.ctl(&["git.diff", &format!("path={file}"), "--wait"]));
    assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], diff_id(&file));
    let text = result(&sandbox.ctl(&["doc.text"]))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let hunks: Vec<u64> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with("@@ -"))
        .map(|(index, _)| u64::try_from(index + 1).unwrap())
        .collect();
    assert_eq!(hunks.len(), 3, "{text}");
    result(&sandbox.ctl(&["view.goto", "target=line", &format!("value={}", hunks[0])]));
    assert_eq!(result(&sandbox.ctl(&["view.cursor"]))["line"], hunks[0]);
    let moved = result(&sandbox.ctl(&["view.goto", "target=hunk", "direction=next"]));
    assert_eq!(moved["line"], hunks[1], "{moved}");
    assert_eq!(result(&sandbox.ctl(&["view.cursor"]))["line"], hunks[1]);
}
