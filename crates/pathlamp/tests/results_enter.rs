//! `view.follow` in a results document as a black box: `pathlamp ctl`
//! against a headless session over its socket, in a throwaway project
//! whose `crates/` holds two files with `fn main`. The results of
//! `search.tree` are `crates/a/main.rs` (line 1), its match (line 2),
//! `crates/b/main.rs` (line 3) and its match (line 4).

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project and the runtime and home directories its processes are
/// pointed at, in a fresh directory removed on drop.
struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = common::scratch("cl-ent-", "/run/pathlamp/t1.sock");
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        let sandbox = Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        sandbox.write("crates/a/main.rs", "// a\nfn main() {}\n");
        sandbox.write("crates/b/main.rs", "fn main() {\n}\n");
        sandbox.write("crates/c/lib.rs", "pub fn c() {}\n");
        sandbox
    }

    fn root(&self) -> PathBuf {
        self.root.join("project")
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// `pathlamp ARGS` in the project.
    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .current_dir(self.root())
            .env("XDG_CACHE_HOME", self.root.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("PATHLAMP")
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null());
        command
    }
}

/// A running `serve --headless` in the sandbox's project, killed on
/// drop.
struct Server(Child);

impl Server {
    fn start(sandbox: &Sandbox) -> Server {
        let stderr = sandbox.root.join("run/server.stderr");
        let child = sandbox
            .pathlamp(&["serve", "--headless", "--session", "t1", "--size", "80x24"])
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = sandbox.root.join("run/pathlamp/t1.sock");
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            common::assert_running(&mut server.0, &socket, &stderr);
            assert!(Instant::now() < give_up, "the server did not come up");
            std::thread::yield_now();
        }
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Sandbox {
    /// `pathlamp ctl --session t1 COMMAND PARAMS`, its result or its
    /// error, whichever it printed.
    fn ctl(&self, command: &[&str]) -> Value {
        let output = self
            .pathlamp(&["ctl", "--session", "t1"])
            .args(command)
            .output()
            .unwrap();
        let text = if output.stdout.is_empty() {
            output.stderr
        } else {
            output.stdout
        };
        serde_json::from_slice(&text)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&text)))
    }

    /// The tree search for `fn main`, finished.
    fn search(&self) {
        self.ctl(&["search.tree", "pattern=fn main", "--wait"]);
        assert_eq!(self.ctl(&["doc.info"])["path"], "results:search.tree");
    }

    fn path(&self, file: &str) -> String {
        self.root().join(file).display().to_string()
    }
}

#[test]
fn following_with_the_cursor_on_a_match_opens_that_file_at_its_line() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    sandbox.search();
    sandbox.ctl(&["view.goto", "target=line", "value=4"]);
    let followed = sandbox.ctl(&["view.follow"]);
    assert!(followed["code"].is_null(), "{followed}");
    assert_eq!(
        sandbox.ctl(&["doc.info"])["path"],
        sandbox.path("crates/b/main.rs")
    );
    assert_eq!(sandbox.ctl(&["view.info"])["cursor"], 1);
    sandbox.ctl(&["nav.back"]);
    assert_eq!(sandbox.ctl(&["doc.info"])["path"], "results:search.tree");
}

#[test]
fn a_match_line_opens_its_file_at_the_matching_line() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    sandbox.search();
    sandbox.ctl(&["view.goto", "target=line", "value=2"]);
    sandbox.ctl(&["view.follow"]);
    assert_eq!(
        sandbox.ctl(&["doc.info"])["path"],
        sandbox.path("crates/a/main.rs")
    );
    assert_eq!(sandbox.ctl(&["view.info"])["cursor"], 2);
}

#[test]
fn a_focused_link_wins_over_the_cursor_line() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    sandbox.search();
    sandbox.ctl(&["view.goto", "target=link", "direction=next"]);
    sandbox.ctl(&["view.follow"]);
    assert_eq!(
        sandbox.ctl(&["doc.info"])["path"],
        sandbox.path("crates/a/main.rs")
    );
}

#[test]
fn after_moving_on_the_cursor_line_is_followed_and_not_the_link_left() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    sandbox.search();
    sandbox.ctl(&["view.goto", "target=link", "direction=next"]);
    sandbox.ctl(&["view.cursor", "line=4"]);
    sandbox.ctl(&["view.follow"]);
    assert_eq!(
        sandbox.ctl(&["doc.info"])["path"],
        sandbox.path("crates/b/main.rs")
    );
}

#[test]
fn a_results_line_with_no_link_is_1002() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    sandbox.ctl(&["config.set", "name=search.result_cap", "value=1"]);
    sandbox.search();
    // The notice that the cap was reached is the third line.
    sandbox.ctl(&["view.goto", "target=line", "value=3"]);
    let error = sandbox.ctl(&["view.follow"]);
    assert_eq!(error["code"], 1002, "{error}");
    assert_eq!(error["data"]["kind"], "view.no_link");
    assert_eq!(sandbox.ctl(&["doc.info"])["path"], "results:search.tree");
}

#[test]
fn in_a_plain_file_following_with_no_focused_link_is_still_1002() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    sandbox.ctl(&[
        "doc.open",
        &format!("path={}", sandbox.path("crates/a/main.rs")),
    ]);
    let error = sandbox.ctl(&["view.follow"]);
    assert_eq!(error["code"], 1002, "{error}");
}
