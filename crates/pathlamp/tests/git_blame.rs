//! `git.blame` as a black box: `pathlamp run --wait`, and `pathlamp ctl`
//! against a headless session over its socket, over a fixture
//! repository built with the real `git` (the core tests'
//! `git_support`, [`BlameFixture`]). Here the test sets the child's
//! environment: an empty `PATH`, and a fake `git` first on `PATH` that
//! records how it was called, or never ends for the file `slow.txt`.

#![cfg(unix)]

mod common;
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use git_support::{BlameFixture, clear_git_variables};
use pathlamp_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// The fixture repository, with beside it a home, a runtime directory,
/// a directory that is in no repository and a `bin` for fake programs.
struct Sandbox {
    fixture: BlameFixture,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let fixture = BlameFixture::new(name);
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
    /// (empty) configuration is the one git reads.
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
    /// real git, except when one of its arguments is `slow.txt`: then
    /// it writes its process id to `slow.pid` and sleeps.
    fn fake_git(&self) {
        let real = real_git();
        let base = self.base().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             for a in \"$@\"; do\n\
               if [ \"$a\" = slow.txt ]; then\n\
                 echo $$ > '{base}/slow.tmp' && mv '{base}/slow.tmp' '{base}/slow.pid'\n\
                 exec sleep 60\n\
               fi\n\
             done\n\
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

fn paths_of(list: &Value) -> Vec<String> {
    list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["path"].as_str().unwrap().to_owned())
        .collect()
}

// Criterion 1: `pathlamp run git.blame path=<fixture-file> --wait`.

#[test]
fn run_wait_returns_the_info_of_the_blame_document() {
    let sandbox = Sandbox::new("bin-blame-run");
    let file = sandbox.fixture.repo.path("src/main.rs");
    let result = result(&sandbox.run(&["git.blame", &format!("path={file}"), "--wait"]));
    assert_eq!(result["path"], format!("git:blame:{file}"), "{result}");
    assert_eq!(result["kind"], "blame", "{result}");
    assert_eq!(result["blocks"], 4, "{result}");
}

#[test]
fn run_wait_with_a_relative_path_blames_the_file_in_the_working_directory() {
    let sandbox = Sandbox::new("bin-blame-relative");
    let file = sandbox.fixture.repo.path("fmt.txt");
    let result = result(&sandbox.run(&["git.blame", "path=fmt.txt", "--wait"]));
    assert_eq!(result["path"], format!("git:blame:{file}"), "{result}");
    assert_eq!(result["blocks"], 3, "{result}");
}

#[test]
fn run_without_a_path_has_no_current_document_and_is_1001() {
    let sandbox = Sandbox::new("bin-blame-no-current");
    let error = error(&sandbox.run(&["git.blame", "--wait"]));
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "doc.no_current", "{error}");
}

#[test]
fn ctl_wait_makes_the_blame_current_under_its_id_and_the_gutter_is_the_fixture_s() {
    let sandbox = Sandbox::new("bin-blame-ctl");
    let _server = Server::start(&sandbox, &sandbox.elsewhere(), None);
    let file = sandbox.fixture.repo.path("src/main.rs");
    result(&sandbox.ctl(&["doc.open", &format!("path={file}")]));
    let blamed = result(&sandbox.ctl(&["git.blame", "--wait"]));
    let id = format!("git:blame:{file}");
    assert_eq!(blamed["path"], id, "{blamed}");
    assert_eq!(result(&sandbox.ctl(&["doc.info"]))["path"], id);
    let paths = paths_of(&result(&sandbox.ctl(&["doc.list"])));
    assert!(paths.contains(&id), "{paths:?}");
    assert!(paths.contains(&file), "{paths:?}");
    let text = result(&sandbox.ctl(&["doc.text", &format!("path={id}")]));
    let bob = BlameFixture::short(&sandbox.fixture.bob);
    assert_eq!(
        text["text"].as_str().unwrap().lines().nth(1),
        Some(format!("{bob} Bob   2024-03-10 │     let x = 2;").as_str()),
        "{text}"
    );
}

// Criterion 5: the call git is given.

#[test]
fn git_is_given_the_blame_call_in_the_file_s_directory_without_an_ignore_file() {
    let sandbox = Sandbox::new("bin-blame-argv");
    sandbox.fake_git();
    let file = sandbox.fixture.repo.path("src/main.rs");
    let mut command = sandbox.pathlamp(
        &sandbox.elsewhere(),
        &["run", "git.blame", &format!("path={file}"), "--wait"],
    );
    command.env("PATH", sandbox.path_with_fakes());
    let result = result(&command.output().unwrap());
    assert_eq!(result["kind"], "blame", "{result}");

    let args = sandbox.read_lines("git.args");
    let blame = args
        .iter()
        .position(|a| a == "blame")
        .unwrap_or_else(|| panic!("{args:?}"));
    assert_eq!(
        args[blame..],
        ["blame", "--incremental", "--no-textconv", "--", "main.rs"],
        "{args:?}"
    );
    let global = &args[..blame];
    let pair = |a: &str, b: &str| global.windows(2).any(|w| w[0] == a && w[1] == b);
    assert!(
        pair("-C", &sandbox.root().join("src").display().to_string()),
        "{args:?}"
    );
    assert!(pair("-c", "core.fsmonitor=false"), "{args:?}");
}

#[test]
fn git_is_given_the_ignore_file_at_the_root_by_its_absolute_path_when_it_exists() {
    let sandbox = Sandbox::new("bin-blame-argv-ignore");
    sandbox.fake_git();
    sandbox.fixture.ignore_format();
    let file = sandbox.fixture.repo.path("src/main.rs");
    let mut command = sandbox.pathlamp(
        &sandbox.elsewhere(),
        &["run", "git.blame", &format!("path={file}"), "--wait"],
    );
    command.env("PATH", sandbox.path_with_fakes());
    result(&command.output().unwrap());

    let args = sandbox.read_lines("git.args");
    let blame = args
        .iter()
        .position(|a| a == "blame")
        .unwrap_or_else(|| panic!("{args:?}"));
    let ignore = format!(
        "--ignore-revs-file={}",
        sandbox.root().join(".git-blame-ignore-revs").display()
    );
    assert_eq!(
        args[blame..],
        [
            "blame",
            "--incremental",
            "--no-textconv",
            ignore.as_str(),
            "--",
            "main.rs"
        ],
        "{args:?}"
    );
}

// Criterion 6: the errors, where the environment matters.

#[test]
fn outside_a_repository_run_wait_prints_1004_not_a_repository() {
    let sandbox = Sandbox::new("bin-blame-outside");
    let file = sandbox.elsewhere().join("notes.txt");
    fs::write(&file, "one\n").unwrap();
    let output = sandbox
        .pathlamp(
            &sandbox.elsewhere(),
            &[
                "run",
                "git.blame",
                &format!("path={}", file.display()),
                "--wait",
            ],
        )
        .output()
        .unwrap();
    let error = error(&output);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
    assert_eq!(error["data"]["reason"], "not_a_repository", "{error}");
}

#[test]
fn outside_a_repository_job_status_shows_the_error() {
    let sandbox = Sandbox::new("bin-blame-outside-status");
    let file = sandbox.elsewhere().join("notes.txt");
    fs::write(&file, "one\n").unwrap();
    let _server = Server::start(&sandbox, &sandbox.elsewhere(), None);
    let handle = result(&sandbox.ctl(&["git.blame", &format!("path={}", file.display())]));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    let status = until("the blame to end", || {
        let status = result(&sandbox.ctl(&["job.status", &format!("job={job}")]));
        (status["state"] != "running").then_some(status)
    });
    assert_eq!(status["state"], "error", "{status}");
    assert_eq!(status["error"]["code"], 1004, "{status}");
    assert_eq!(
        status["error"]["data"]["kind"], "git.unavailable",
        "{status}"
    );
    assert_eq!(
        status["error"]["data"]["reason"], "not_a_repository",
        "{status}"
    );
}

#[test]
fn with_no_git_on_path_it_is_1004_missing() {
    let sandbox = Sandbox::new("bin-blame-missing");
    let file = sandbox.fixture.repo.path("src/main.rs");
    let mut command = sandbox.pathlamp(
        &sandbox.root(),
        &["run", "git.blame", &format!("path={file}"), "--wait"],
    );
    command.env("PATH", "");
    let error = error(&command.output().unwrap());
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "git.unavailable", "{error}");
    assert_eq!(error["data"]["reason"], "missing", "{error}");
}

#[test]
fn an_untracked_file_is_1001_not_tracked() {
    let sandbox = Sandbox::new("bin-blame-untracked");
    sandbox.fixture.repo.write("new.txt", b"fresh\n");
    let error = error(&sandbox.run(&["git.blame", "path=new.txt", "--wait"]));
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "git.not_tracked", "{error}");
}

// Criterion 7: cancelling a running `git.blame`, and the JSON a client
// gets never carries the raw ESC of an author's name.

#[test]
fn job_cancel_on_a_running_git_blame_ends_it_cancelled_and_no_document_appears() {
    let sandbox = Sandbox::new("bin-blame-cancel");
    sandbox.fake_git();
    sandbox.fixture.repo.write("slow.txt", b"slow\n");
    let slow = sandbox.fixture.repo.path("slow.txt");
    let path = sandbox.path_with_fakes();
    let _server = Server::start(&sandbox, &sandbox.root(), Some(&path));
    let handle = result(&sandbox.ctl(&["git.blame", &format!("path={slow}")]));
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

    // A later blame finishes after the cancelled one's worker has: by
    // then, a document of the cancelled one would be there.
    let file = sandbox.fixture.repo.path("src/main.rs");
    let later = result(&sandbox.ctl(&["git.blame", &format!("path={file}"), "--wait"]));
    assert_eq!(later["path"], format!("git:blame:{file}"), "{later}");
    let status = result(&sandbox.ctl(&["job.status", &format!("job={job}")]));
    assert_eq!(status["state"], "cancelled", "{status}");
    let paths = paths_of(&result(&sandbox.ctl(&["doc.list"])));
    assert!(!paths.contains(&format!("git:blame:{slow}")), "{paths:?}");
    assert_eq!(
        result(&sandbox.ctl(&["doc.info"]))["path"],
        format!("git:blame:{file}")
    );
}

#[test]
fn the_json_of_the_result_and_of_doc_text_has_no_esc_byte() {
    let sandbox = Sandbox::new("bin-blame-esc");
    let _server = Server::start(&sandbox, &sandbox.root(), None);
    let file = sandbox.fixture.repo.path("escape.txt");
    let output = sandbox.ctl(&["git.blame", &format!("path={file}"), "--wait"]);
    assert!(!output.stdout.contains(&0x1b));
    assert_eq!(result(&output)["kind"], "blame");
    let output = sandbox.ctl(&["doc.text", &format!("path=git:blame:{file}")]);
    assert!(!output.stdout.contains(&0x1b), "raw ESC in doc.text's JSON");
    let text = result(&output)["text"].as_str().unwrap().to_owned();
    assert!(text.contains("Eve ^[[31mRed"), "{text}");
}
