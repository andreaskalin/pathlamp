//! `view.follow` in a results document as a black box: `codeless ctl`
//! against a headless session over its socket, in a throwaway project
//! whose `crates/` holds two files with `fn main`. The results of
//! `search.tree` are `crates/a/main.rs` (line 1), its match (line 2),
//! `crates/b/main.rs` (line 3) and its match (line 4).

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project and the runtime and home directories its processes are
/// pointed at, in a fresh directory removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-enter-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["project/.git", "home", "run"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let sandbox = Sandbox(fs::canonicalize(dir).unwrap());
        sandbox.write("crates/a/main.rs", "// a\nfn main() {}\n");
        sandbox.write("crates/b/main.rs", "fn main() {\n}\n");
        sandbox.write("crates/c/lib.rs", "pub fn c() {}\n");
        sandbox
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// `codeless ARGS` in the project.
    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
        command
            .args(args)
            .current_dir(self.root())
            .env("XDG_CACHE_HOME", self.0.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.0.join("run"))
            .env("HOME", self.0.join("home"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        command
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A running `serve --headless` in the sandbox's project, killed on
/// drop.
struct Server(Child);

impl Server {
    fn start(sandbox: &Sandbox) -> Server {
        let child = sandbox
            .codeless(&["serve", "--headless", "--session", "t1", "--size", "80x24"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = sandbox.0.join("run/codeless/t1.sock");
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            assert!(
                server.0.try_wait().unwrap().is_none(),
                "the server exited early"
            );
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
    /// `codeless ctl --session t1 COMMAND PARAMS`, its result or its
    /// error, whichever it printed.
    fn ctl(&self, command: &[&str]) -> Value {
        let output = self
            .codeless(&["ctl", "--session", "t1"])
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
    sandbox.ctl(&["view.cursor", "line=4"]);
    sandbox.ctl(&["view.follow"]);
    assert_eq!(
        sandbox.ctl(&["doc.info"])["path"],
        sandbox.path("crates/a/main.rs")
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
