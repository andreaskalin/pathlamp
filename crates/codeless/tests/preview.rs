//! `dir.preview` as a black box: `codeless ctl --wait` against a
//! headless session over its socket, after `dir.open` of a throwaway
//! directory.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);

/// A directory to preview and the runtime and home directories the
/// processes are pointed at, in a fresh directory removed on drop.
struct Sandbox {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let dir = tempfile::Builder::new()
            .prefix("codeless-preview-")
            .tempdir()
            .unwrap();
        for sub in ["listed", "home", "run"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        let sandbox = Sandbox {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        fs::write(
            sandbox.listed().join("notes.md"),
            "# Notes\n\nA paragraph.\n",
        )
        .unwrap();
        sandbox
    }

    fn listed(&self) -> PathBuf {
        self.root.join("listed")
    }

    /// `codeless ARGS` in the sandbox.
    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = common::codeless();
        command
            .args(args)
            .current_dir(&self.root)
            .env("XDG_CACHE_HOME", self.root.join("xdg-cache"))
            .env("XDG_RUNTIME_DIR", self.root.join("run"))
            .env("HOME", self.root.join("home"))
            .env_remove("CODELESS")
            .env_remove("CODELESS_ROOT")
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        command
    }

    /// The result `codeless ctl --session t1 ARGS` prints, which must
    /// succeed.
    fn ctl(&self, args: &[&str]) -> Value {
        let mut full = vec!["ctl", "--session", "t1"];
        full.extend_from_slice(args);
        let output = self.codeless(&full).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }
}

/// A running `serve --headless` in the sandbox, killed on drop.
struct Server(Child);

impl Server {
    fn start(sandbox: &Sandbox) -> Server {
        let child = sandbox
            .codeless(&["serve", "--headless", "--session", "t1", "--size", "80x24"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = sandbox.root.join("run/codeless/t1.sock");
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

#[test]
fn ctl_wait_prints_the_preview_of_the_entry_under_the_cursor() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    let listed = sandbox.listed();
    sandbox.ctl(&["dir.open", &format!("path={}", listed.display())]);
    let result = sandbox.ctl(&["dir.preview", "--wait"]);
    assert_eq!(result["kind"], "document", "{result}");
    assert_eq!(
        result["path"],
        listed.join("notes.md").to_string_lossy().as_ref()
    );
    assert_eq!(result["document"]["kind"], "markdown");
    assert_eq!(result["document"]["blocks"].as_array().unwrap().len(), 2);
    assert_eq!(result["truncated"], false);
}
