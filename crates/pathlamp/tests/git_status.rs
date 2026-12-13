//! `git.status` as a black box: `pathlamp run --wait`, and `pathlamp
//! ctl` against a headless session over its socket, over repositories
//! built with the real `git` (the core tests' `git_support`). Here the
//! test sets the child's environment: a home of its own (so the
//! reader's `~/.gitconfig` is not read, or a hostile one is), an empty
//! `PATH`, and a fake `git` first on `PATH` that records how it was
//! called.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use git_support::{Repo, clear_git_variables};
use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

const ID: &str = "results:git.status";

/// A repository with three committed files and `old.rs`, with beside
/// it a home, a runtime directory, a directory that is in no
/// repository and a `bin` for fake programs. Nothing is changed yet.
struct Sandbox {
    repo: Repo,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let mut repo = Repo::new(name);
        common::assert_fits(repo.base(), "/run/pathlamp/t1.sock");
        repo.write("a-modified.txt", b"one\n");
        repo.write("b-staged.txt", b"one\n");
        repo.write("keep.txt", b"keep\n");
        repo.write("old.rs", b"fn old() {}\n");
        repo.commit("Add files");
        for sub in ["home", "run", "elsewhere", "bin"] {
            fs::create_dir_all(repo.base().join(sub)).unwrap();
        }
        Sandbox { repo }
    }

    /// `a-modified.txt` changed in the work tree only, `b-staged.txt`
    /// changed and staged, `c-untracked.md` new.
    fn three_changes(&self) {
        self.repo.write("a-modified.txt", b"one\ntwo\n");
        self.repo.write("b-staged.txt", b"one\ntwo\n");
        self.repo.git(&["add", "b-staged.txt"]);
        self.repo.write("c-untracked.md", b"# new\n");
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

    /// A fake `bin/git` that records its arguments and then runs the
    /// real git.
    fn fake_git(&self) {
        let real = real_git();
        let base = self.base().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{base}/git.args'\n\
             exec '{real}' \"$@\"\n",
            real = real.display()
        );
        let program = self.base().join("bin/git");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `PATH` with the sandbox's `bin` first.
    fn path_with_fakes(&self) -> String {
        format!(
            "{}:{}",
            self.base().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        )
    }

    fn read_lines(&self, name: &str) -> Vec<String> {
        fs::read_to_string(self.base().join(name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// The link target of `relative`: its absolute path, `%` escaped as
    /// `%25`, then `:1:1` (a name ending in `:<digits>` stays the name).
    fn target(&self, relative: &str) -> String {
        format!("{}:1:1", self.repo.path(relative).replace('%', "%25"))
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

/// The text of the results document, line by line.
fn lines(sandbox: &Sandbox) -> Vec<String> {
    result(&sandbox.ctl(&["doc.text", &format!("path={ID}")]))["text"]
        .as_str()
        .unwrap()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// The results document's links: the line each is on and its target.
fn links(sandbox: &Sandbox) -> Vec<(u64, String)> {
    result(&sandbox.ctl(&["doc.links", &format!("path={ID}")]))["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            (
                link["source"]["start"]["line"].as_u64().unwrap(),
                link["target"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The rows `view.render` shows.
fn rendered(sandbox: &Sandbox) -> Vec<String> {
    result(&sandbox.ctl(&["view.render"]))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .collect()
}

// Criterion 1: `pathlamp run git.status --wait` with one modified, one
// staged and one untracked file.

#[test]
fn run_wait_returns_the_info_of_the_results_document_and_the_entries() {
    let sandbox = Sandbox::new("bin-run");
    sandbox.three_changes();
    let result = result(&sandbox.run(&["git.status", "--wait"]));
    assert_eq!(result["path"], ID, "{result}");
    assert_eq!(result["kind"], "results", "{result}");
    assert_eq!(result["blocks"], 3, "{result}");
    assert_ne!(result.get("truncated"), Some(&json!(true)), "{result}");
    let repo = &sandbox.repo;
    assert_eq!(
        result["entries"],
        json!([
            {
                "path": repo.path("a-modified.txt"),
                "status": "modified",
                "staged": false,
                "unstaged": true,
            },
            {
                "path": repo.path("b-staged.txt"),
                "status": "modified",
                "staged": true,
                "unstaged": false,
            },
            {
                "path": repo.path("c-untracked.md"),
                "status": "untracked",
                "staged": false,
                "unstaged": true,
            },
        ]),
        "{result}"
    );
}

#[test]
fn ctl_wait_makes_the_list_current_with_git_s_lines_each_linking_to_its_file() {
    let sandbox = Sandbox::new("bin-ctl");
    sandbox.three_changes();
    let _server = Server::start(&sandbox);
    let listed = result(&sandbox.ctl(&["git.status", "--wait"]));
    assert_eq!(listed["path"], ID, "{listed}");
    assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], ID);
    assert_eq!(
        lines(&sandbox),
        [" M a-modified.txt", "M  b-staged.txt", "?? c-untracked.md"]
    );
    assert_eq!(
        links(&sandbox),
        [
            (1, sandbox.target("a-modified.txt")),
            (2, sandbox.target("b-staged.txt")),
            (3, sandbox.target("c-untracked.md")),
        ]
    );
    // Enter on a line (`view.follow` with the cursor on it) opens the
    // file.
    result(&sandbox.ctl(&["view.goto", "target=line", "value=3"]));
    result(&sandbox.ctl(&["view.follow"]));
    assert_eq!(
        result(&sandbox.ctl(&["doc.info"]))["path"],
        sandbox.repo.path("c-untracked.md")
    );
}

#[test]
fn a_file_named_like_a_line_number_opens_as_itself() {
    let sandbox = Sandbox::new("bin-colon");
    sandbox.repo.write("a:2", b"one\ntwo\nthree\n");
    sandbox.repo.write("p%41.txt", b"percent\n");
    let _server = Server::start(&sandbox);
    result(&sandbox.ctl(&["git.status", "--wait"]));
    assert_eq!(lines(&sandbox), ["?? a:2", "?? p%41.txt"]);
    assert_eq!(
        links(&sandbox),
        [(1, sandbox.target("a:2")), (2, sandbox.target("p%41.txt"))]
    );
    result(&sandbox.ctl(&["view.goto", "target=line", "value=1"]));
    result(&sandbox.ctl(&["view.follow"]));
    assert_eq!(
        result(&sandbox.ctl(&["doc.info"]))["path"],
        sandbox.repo.path("a:2")
    );
    assert_eq!(result(&sandbox.ctl(&["view.info"]))["cursor"], 1);
    result(&sandbox.ctl(&["nav.back"]));
    result(&sandbox.ctl(&["view.goto", "target=line", "value=2"]));
    result(&sandbox.ctl(&["view.follow"]));
    assert_eq!(
        result(&sandbox.ctl(&["doc.info"]))["path"],
        sandbox.repo.path("p%41.txt")
    );
}

#[test]
fn git_is_given_the_status_call_and_paths_are_from_the_root_wherever_it_runs() {
    let sandbox = Sandbox::new("bin-argv");
    sandbox.repo.write("src/lib.rs", b"pub fn f() {}\n");
    sandbox.fake_git();
    let mut command = sandbox.pathlamp(
        &sandbox.root().join("src"),
        &["run", "git.status", "--wait"],
    );
    command.env("PATH", sandbox.path_with_fakes());
    let listed = result(&command.output().unwrap());
    // Run in `src/`, the path is still from the root.
    assert_eq!(
        listed["entries"][0]["path"],
        sandbox.repo.path("src/lib.rs")
    );

    let args = sandbox.read_lines("git.args");
    let status = args
        .iter()
        .position(|a| a == "status")
        .unwrap_or_else(|| panic!("{args:?}"));
    let call = &args[status..];
    for flag in ["--porcelain=v1", "-z", "--branch", "--untracked-files=all"] {
        assert!(call.iter().any(|a| a == flag), "{flag} in {args:?}");
    }
    let global = &args[..status];
    assert!(global.contains(&"--no-pager".to_owned()), "{args:?}");
    let pair = |a: &str, b: &str| global.windows(2).any(|w| w[0] == a && w[1] == b);
    assert!(pair("-c", "core.quotePath=false"), "{args:?}");
    assert!(pair("-c", "core.fsmonitor=false"), "{args:?}");
}

#[test]
fn a_reader_s_gitconfig_does_not_change_the_list() {
    let sandbox = Sandbox::new("bin-gitconfig");
    sandbox.three_changes();
    fs::write(
        sandbox.home().join(".gitconfig"),
        "[color]\n\tui = always\n\tstatus = always\n\
         [status]\n\tshowUntrackedFiles = no\n\trelativePaths = true\n\tshort = true\n\
         [core]\n\tquotePath = true\n",
    )
    .unwrap();
    sandbox.repo.write("d/e/f.txt", b"deep\n");
    sandbox.repo.write("é.txt", b"accent\n");
    let mut command = sandbox.pathlamp(&sandbox.root().join("d"), &["run", "git.status", "--wait"]);
    let listed = result(&command.output().unwrap());
    let paths: Vec<&str> = listed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    let repo = &sandbox.repo;
    assert_eq!(
        paths,
        [
            repo.path("a-modified.txt"),
            repo.path("b-staged.txt"),
            repo.path("c-untracked.md"),
            repo.path("d/e/f.txt"),
            repo.path("é.txt"),
        ]
    );
}

// Criterion 2: a renamed file, staged with `git mv` and then edited.

#[test]
fn a_renamed_file_reports_renamed_with_its_old_path_and_links_to_the_new_one() {
    let sandbox = Sandbox::new("bin-rename");
    sandbox.repo.git(&["mv", "old.rs", "new.rs"]);
    sandbox.repo.write("new.rs", b"fn old() {}\nfn more() {}\n");
    let listed = result(&sandbox.run(&["git.status", "--wait"]));
    assert_eq!(
        listed["entries"],
        json!([{
            "path": sandbox.repo.path("new.rs"),
            "old_path": sandbox.repo.path("old.rs"),
            "status": "renamed",
            "staged": true,
            "unstaged": true,
        }]),
        "{listed}"
    );
    let _server = Server::start(&sandbox);
    result(&sandbox.ctl(&["git.status", "--wait"]));
    assert_eq!(lines(&sandbox), ["RM old.rs -> new.rs"]);
    assert_eq!(links(&sandbox), [(1, sandbox.target("new.rs"))]);
}

// Criterion 3: no changes, through the binary.

#[test]
fn run_wait_on_a_clean_work_tree_is_the_notice_and_no_entries() {
    let sandbox = Sandbox::new("bin-clean");
    let listed = result(&sandbox.run(&["git.status", "--wait"]));
    assert_eq!(listed["path"], ID, "{listed}");
    assert_eq!(listed["blocks"], 1, "{listed}");
    assert_eq!(listed["entries"], json!([]), "{listed}");
}

// Criterion 4: outside a repository, no git, and a raw ESC in a name.

#[test]
fn outside_a_repository_it_is_1004_not_a_repository() {
    let sandbox = Sandbox::new("bin-outside");
    let output = sandbox
        .pathlamp(&sandbox.elsewhere(), &["run", "git.status", "--wait"])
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
    let mut command = sandbox.pathlamp(&sandbox.root(), &["run", "git.status", "--wait"]);
    command.env("PATH", "");
    let error = error(&command.output().unwrap());
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
    assert_eq!(error["data"]["reason"], "missing", "{error}");
}

#[test]
fn a_raw_esc_in_a_file_name_is_shown_as_caret_bracket_in_view_render() {
    let sandbox = Sandbox::new("bin-esc");
    sandbox.repo.write("es\x1b[31mc.txt", b"hostile\n");
    sandbox.repo.write("nl\nx.txt", b"hostile\n");
    sandbox.repo.write("rtl\u{202e}txt.md", b"hostile\n");
    let _server = Server::start(&sandbox);
    let output = sandbox.ctl(&["git.status", "--wait"]);
    assert!(
        !output.stdout.contains(&0x1b),
        "raw ESC in the result's JSON"
    );
    result(&output);
    assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], ID);

    let output = sandbox.ctl(&["view.render"]);
    assert!(
        !output.stdout.contains(&0x1b),
        "raw ESC in view.render's JSON"
    );
    let rows = rendered(&sandbox);
    let all = rows.join("\n");
    assert!(
        rows.iter().any(|row| row.contains("?? es^[[31mc.txt")),
        "{all}"
    );
    assert!(!all.contains('\x1b'), "{all}");
    assert!(!all.contains('\u{202e}'), "{all}");
    // The newline in a name does not start a row of its own: the name's
    // end is on the row its start is on.
    assert!(
        rows.iter()
            .any(|row| row.contains("?? nl") && row.contains("x.txt")),
        "{all}"
    );
    assert!(
        !rows.iter().any(|row| row.trim_start().starts_with("x.txt")),
        "{all}"
    );
}

// Criterion 6: a deleted file's line links nowhere.

#[test]
fn enter_on_a_deleted_file_s_line_is_1002_and_the_list_stays() {
    let sandbox = Sandbox::new("bin-deleted");
    sandbox.repo.git(&["rm", "-q", "a-modified.txt"]);
    fs::remove_file(sandbox.root().join("b-staged.txt")).unwrap();
    let _server = Server::start(&sandbox);
    let listed = result(&sandbox.ctl(&["git.status", "--wait"]));
    assert_eq!(listed["entries"][0]["status"], "deleted", "{listed}");
    assert_eq!(listed["entries"][1]["status"], "deleted", "{listed}");
    assert_eq!(lines(&sandbox), ["D  a-modified.txt", " D b-staged.txt"]);
    assert_eq!(links(&sandbox), []);
    for line in ["1", "2"] {
        result(&sandbox.ctl(&["view.goto", "target=line", &format!("value={line}")]));
        let error = error(&sandbox.ctl(&["view.follow"]));
        assert_eq!(error["code"], 1002, "{error}");
        assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], ID);
    }
}

// status-refresh: run again from the list, in the repository it is about.

#[test]
fn run_git_status_twice_in_one_session_lists_the_same_changes_both_times() {
    let a = Sandbox::new("bin-refresh-a");
    a.repo.write("a-modified.txt", b"one\ntwo\n");
    let b = Sandbox::new("bin-refresh-b");
    // The session starts in `b`; its socket is `b`'s, so `ctl` is `b`'s.
    let _server = Server::start(&b);
    result(&b.ctl(&["doc.open", &format!("path={}", a.repo.path("keep.txt"))]));
    for _ in 0..2 {
        let listed = result(&b.ctl(&["git.status", "--wait"]));
        assert_eq!(listed["path"], ID, "{listed}");
        assert_eq!(lines(&b), [" M a-modified.txt"]);
    }
}
