//! `git.show` as a black box: `pathlamp run --wait`, and `pathlamp ctl`
//! against a headless session over its socket, over a fixture
//! repository built with the real `git` (the core tests'
//! `git_support`). Here the test sets the child's environment: a
//! hostile `~/.gitconfig`, an empty `PATH`, and a fake `git` first on
//! `PATH` that records how it was called or never ends.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use git_support::{Fixture, clear_git_variables};
use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// The fixture repository, with beside it a home, a runtime directory,
/// a directory that is in no repository and a `bin` for fake programs.
struct Sandbox {
    fixture: Fixture,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let fixture = Fixture::new(name);
        common::assert_fits(fixture.repo.base(), "/run/pathlamp/t1.sock");
        for sub in ["home", "run", "elsewhere", "bin"] {
            fs::create_dir_all(fixture.repo.base().join(sub)).unwrap();
        }
        Sandbox { fixture }
    }

    fn base(&self) -> &Path {
        self.fixture.repo.base()
    }

    fn root(&self) -> PathBuf {
        self.fixture.repo.root()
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

    /// The `HOME/.gitconfig` of a reader who wants colour, a pager, an
    /// external diff and signatures; the pager and the diff program
    /// write a marker file if they ever run.
    fn hostile_gitconfig(&self) {
        let marker = |name: &str| {
            let program = self.base().join("bin").join(name);
            fs::write(
                &program,
                format!(
                    "#!/bin/sh\ntouch '{}'\ncat\n",
                    self.base().join(format!("{name}.ran")).display()
                ),
            )
            .unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            program.display().to_string()
        };
        let pager = marker("pager");
        let diff = marker("external-diff");
        fs::write(
            self.home().join(".gitconfig"),
            format!(
                "[color]\n\tui = always\n[core]\n\tpager = {pager}\n\
                 [diff]\n\texternal = {diff}\n[log]\n\tshowSignature = true\n"
            ),
        )
        .unwrap();
    }

    fn ran(&self, marker: &str) -> bool {
        self.base().join(format!("{marker}.ran")).exists()
    }

    /// A fake `bin/git` that records its arguments and some of its
    /// environment and then runs the real git, except for the id `slow`,
    /// for which it writes its process id to `slow.pid` and sleeps.
    fn fake_git(&self) {
        let real = real_git();
        let base = self.base().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             for a in \"$@\"; do last=\"$a\"; done\n\
             if [ \"$last\" = slow ]; then\n\
               echo $$ > '{base}/slow.tmp' && mv '{base}/slow.tmp' '{base}/slow.pid'\n\
               exec sleep 60\n\
             fi\n\
             for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{base}/git.args'\n\
             printf 'GIT_OPTIONAL_LOCKS=%s\\nGIT_TERMINAL_PROMPT=%s\\nLC_ALL=%s\\n' \
               \"$GIT_OPTIONAL_LOCKS\" \"$GIT_TERMINAL_PROMPT\" \"$LC_ALL\" > '{base}/git.env'\n\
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
    /// Started in `dir`, with `PATH` set to `path` when given.
    fn start(sandbox: &Sandbox, dir: &Path, path: Option<&str>) -> Server {
        let stderr = sandbox.base().join("server.stderr");
        let mut command = sandbox.pathlamp(
            dir,
            &["serve", "--headless", "--session", "t1", "--size", "80x24"],
        );
        command
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr));
        if let Some(path) = path {
            command.env("PATH", path);
        }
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

/// Whether process `pid` is gone; a zombie runs nothing and counts.
fn gone(pid: &str) -> bool {
    let state = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&state.stdout);
    state.trim().is_empty() || state.trim().starts_with('Z')
}

// Criterion 1: `pathlamp run git.show id=<commit> --wait`, and the text
// is git's own output whatever the reader's `~/.gitconfig` says. The
// document is a `diff` document since git 2's diff-document.

#[test]
fn run_wait_returns_the_info_of_the_diff_document_and_its_parents() {
    let sandbox = Sandbox::new("bin-run");
    let id = sandbox.fixture.second.clone();
    let result = result(&sandbox.run(&["git.show", &format!("id={id}"), "--wait"]));
    assert_eq!(result["path"], format!("git:show:{id}"), "{result}");
    assert_eq!(result["kind"], "diff", "{result}");
    assert_eq!(result["parents"], json!([sandbox.fixture.root]), "{result}");
}

#[test]
fn with_a_hostile_gitconfig_the_text_is_still_what_git_show_raw_prints() {
    let sandbox = Sandbox::new("bin-hostile");
    sandbox.hostile_gitconfig();
    let _server = Server::start(&sandbox, &sandbox.root(), None);
    for id in [&sandbox.fixture.second, &sandbox.fixture.root] {
        let shown = result(&sandbox.ctl(&["git.show", &format!("id={id}"), "--wait"]));
        assert_eq!(shown["path"], format!("git:show:{id}"), "{shown}");
        assert_eq!(
            result(&sandbox.ctl(&["doc.info"]))["path"],
            format!("git:show:{id}")
        );
        let text = result(&sandbox.ctl(&["doc.text", &format!("path=git:show:{id}")]));
        // git's own output, but for the header dates, which pathlamp
        // shows readable: the fixture's commits are at 1700000000 and
        // 1700000100 seconds, UTC.
        let (epoch, readable) = if id == &sandbox.fixture.root {
            ("1700000000", "2023-11-14 22:13")
        } else {
            ("1700000100", "2023-11-14 22:15")
        };
        let raw = String::from_utf8(sandbox.fixture.repo.show(id)).unwrap();
        let expected = raw.replace(
            &format!("> {epoch} +0000\n"),
            &format!("> {readable} +0000\n"),
        );
        assert_ne!(expected, raw, "{id}: the dates are rewritten");
        assert_eq!(text["text"], expected, "{id}");
    }
    let run = result(&sandbox.run(&["git.show", "id=HEAD~1", "--wait"]));
    assert_eq!(
        run["parents"],
        json!([sandbox.fixture.main_change, sandbox.fixture.side])
    );
    assert!(!sandbox.ran("pager"), "the configured pager ran");
    assert!(!sandbox.ran("external-diff"), "the external diff ran");
}

#[test]
fn git_is_run_without_a_pager_with_options_ended_and_a_read_only_environment() {
    let sandbox = Sandbox::new("bin-argv");
    sandbox.fake_git();
    let id = sandbox.fixture.second.clone();
    let mut command = sandbox.pathlamp(
        &sandbox.root(),
        &["run", "git.show", &format!("id={id}"), "--wait"],
    );
    command.env("PATH", sandbox.path_with_fakes());
    let result = result(&command.output().unwrap());
    assert_eq!(result["parents"], json!([sandbox.fixture.root]));

    let args = sandbox.read_lines("git.args");
    let show = args
        .iter()
        .position(|a| a == "show")
        .unwrap_or_else(|| panic!("{args:?}"));
    assert_eq!(
        args[show..],
        [
            "show",
            "--format=raw",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-show-signature",
            "--end-of-options",
            id.as_str(),
        ],
        "{args:?}"
    );
    let global = &args[..show];
    assert!(global.contains(&"--no-pager".to_owned()), "{args:?}");
    let pair = |a: &str, b: &str| global.windows(2).any(|w| w[0] == a && w[1] == b);
    assert!(pair("-c", "core.quotePath=false"), "{args:?}");
    assert!(pair("-c", "core.fsmonitor=false"), "{args:?}");
    assert!(
        pair("-C", &sandbox.root().display().to_string()),
        "{args:?}"
    );
    assert_eq!(
        sandbox.read_lines("git.env"),
        ["GIT_OPTIONAL_LOCKS=0", "GIT_TERMINAL_PROMPT=0", "LC_ALL=C"]
    );
}

// Criterion 4: the errors, where the environment matters.

#[test]
fn an_id_that_starts_with_a_dash_is_invalid_params_and_no_file_is_written() {
    let sandbox = Sandbox::new("bin-dash");
    let error = error(&sandbox.run(&["git.show", "id=--output=x", "--wait"]));
    assert_eq!(error["code"], -32602, "{error}");
    assert_eq!(error["data"]["kind"], "git.invalid_id", "{error}");
    assert!(!sandbox.root().join("x").exists());
    assert!(!sandbox.elsewhere().join("x").exists());
}

#[test]
fn an_unknown_id_is_1001_unknown_commit() {
    let sandbox = Sandbox::new("bin-unknown");
    let error = error(&sandbox.run(&["git.show", "id=no-such-commit", "--wait"]));
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "git.unknown_commit", "{error}");
}

#[test]
fn outside_a_repository_it_is_1004_not_a_repository() {
    let sandbox = Sandbox::new("bin-outside");
    let output = sandbox
        .pathlamp(
            &sandbox.elsewhere(),
            &["run", "git.show", "id=HEAD", "--wait"],
        )
        .output()
        .unwrap();
    let error = error(&output);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
    assert_eq!(error["data"]["reason"], "not_a_repository", "{error}");
}

#[test]
fn with_no_git_on_path_it_is_1004_missing_and_a_git_in_the_working_directory_never_runs() {
    let sandbox = Sandbox::new("bin-missing");
    // A `git` in the working directory, which a lookup must never find.
    let planted = sandbox.root().join("git");
    fs::write(
        &planted,
        format!(
            "#!/bin/sh\ntouch '{}'\n",
            sandbox.base().join("planted.ran").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&planted, fs::Permissions::from_mode(0o755)).unwrap();
    for path in ["", "."] {
        let mut command =
            sandbox.pathlamp(&sandbox.root(), &["run", "git.show", "id=HEAD", "--wait"]);
        command.env("PATH", path);
        let error = error(&command.output().unwrap());
        assert_eq!(error["code"], 1004, "PATH={path:?}: {error}");
        assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
        assert_eq!(error["data"]["reason"], "missing", "{error}");
    }
    assert!(!sandbox.ran("planted"));
}

// Criterion 5: a blamed line's commit, then its parent, through `ctl
// --wait` against a headless session that runs outside the repository.

#[test]
fn ctl_wait_shows_the_commit_of_a_blamed_line_and_then_its_parent() {
    let sandbox = Sandbox::new("bin-chain");
    // The session's working directory is in no repository: git must run
    // where the open file is, and then where the first show ran.
    let _server = Server::start(&sandbox, &sandbox.elsewhere(), None);
    result(&sandbox.ctl(&[
        "doc.open",
        &format!("path={}", sandbox.fixture.repo.path("notes.txt")),
    ]));
    let blamed = sandbox.fixture.repo.blame_line("notes.txt", 2);
    assert_eq!(blamed, sandbox.fixture.second);

    let first = result(&sandbox.ctl(&["git.show", &format!("id={blamed}"), "--wait"]));
    assert_eq!(first["path"], format!("git:show:{blamed}"), "{first}");
    let parent = first["parents"][0]
        .as_str()
        .unwrap_or_else(|| panic!("{first}"))
        .to_owned();
    assert_eq!(parent, sandbox.fixture.root);

    let second = result(&sandbox.ctl(&["git.show", &format!("id={parent}"), "--wait"]));
    assert_eq!(second["path"], format!("git:show:{parent}"), "{second}");
    assert_eq!(second["parents"], json!([]), "{second}");
    assert_eq!(
        result(&sandbox.ctl(&["doc.info"]))["path"],
        format!("git:show:{parent}")
    );
}

// Criterion 6: the JSON a client gets never carries the raw ESC byte of
// a diff.

#[test]
fn the_json_of_doc_text_and_of_the_result_has_no_esc_byte() {
    let sandbox = Sandbox::new("bin-esc");
    let _server = Server::start(&sandbox, &sandbox.root(), None);
    let id = sandbox.fixture.escape.clone();
    let output = sandbox.ctl(&["git.show", &format!("id={id}"), "--wait"]);
    assert!(!output.stdout.contains(&0x1b));
    result(&output);
    let output = sandbox.ctl(&["doc.text", &format!("path=git:show:{id}")]);
    assert!(!output.stdout.contains(&0x1b), "raw ESC in doc.text's JSON");
    let text = result(&output)["text"].as_str().unwrap().to_owned();
    assert!(
        text.lines().any(|l| l == "+red ^[[31mALERT^[[0m done"),
        "{text}"
    );
}

// Criterion 7: cancelling a running `git.show`.

#[test]
fn job_cancel_on_a_running_git_show_ends_it_cancelled_and_no_document_appears() {
    let sandbox = Sandbox::new("bin-cancel");
    sandbox.fake_git();
    let path = sandbox.path_with_fakes();
    let _server = Server::start(&sandbox, &sandbox.root(), Some(&path));
    let handle = result(&sandbox.ctl(&["git.show", "id=slow"]));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    // The fake git is running and will not end by itself.
    let pid = until("the fake git to start", || {
        fs::read_to_string(sandbox.base().join("slow.pid"))
            .ok()
            .map(|text| text.trim().to_owned())
    });

    let status = result(&sandbox.ctl(&["job.cancel", &format!("job={job}")]));
    assert_eq!(status["state"], "cancelled", "{status}");
    let waited = error(&sandbox.ctl(&["job.wait", &format!("job={job}")]));
    assert_eq!(waited["code"], 1005, "{waited}");
    until("the fake git to be ended", || gone(&pid).then_some(()));

    // A later show finishes after the cancelled one's worker has: by
    // then, a document of the cancelled one would be there.
    let later = result(&sandbox.ctl(&["git.show", "id=HEAD", "--wait"]));
    assert_eq!(later["path"], "git:show:HEAD", "{later}");
    let status = result(&sandbox.ctl(&["job.status", &format!("job={job}")]));
    assert_eq!(status["state"], "cancelled", "{status}");
    let list = result(&sandbox.ctl(&["doc.list"]));
    let paths: Vec<&str> = list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap())
        .collect();
    assert!(!paths.contains(&"git:show:slow"), "{paths:?}");
    assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], "git:show:HEAD");
}
