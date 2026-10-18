//! `search.tree` as a black box: `codeless ctl --wait` against a
//! headless session over its socket, and `codeless run --wait`, in a
//! throwaway project whose `crates/` holds two files with `fn main` and
//! one without.

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A project and the runtime and home directories its processes are
/// pointed at, in a fresh directory removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-tree-{}-{}",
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

    /// The result `codeless ARGS` prints, which must succeed.
    fn result(&self, args: &[&str]) -> Value {
        let output = self.codeless(args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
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

fn the_two_files() -> Value {
    json!([
        {"path": "crates/a/main.rs", "matches": 1},
        {"path": "crates/b/main.rs", "matches": 1},
    ])
}

#[test]
fn ctl_wait_prints_the_final_result_with_each_path_relative_to_the_root() {
    let sandbox = Sandbox::new();
    let _server = Server::start(&sandbox);
    let result = sandbox.result(&[
        "ctl",
        "--session",
        "t1",
        "search.tree",
        "pattern=fn main",
        "scope=subtree",
        "path=crates",
        "--wait",
    ]);
    assert_eq!(
        result["files"].as_array().map(Vec::len),
        Some(2),
        "{result}"
    );
    assert_eq!(result["files"], the_two_files());
    assert_eq!(result["matches"], 2);
    assert_eq!(result["document"], "results:search.tree");
}

#[test]
fn run_wait_prints_the_final_result() {
    let sandbox = Sandbox::new();
    let result = sandbox.result(&[
        "run",
        "search.tree",
        "pattern=fn main",
        "path=crates",
        "--wait",
    ]);
    assert_eq!(result["files"], the_two_files());
    assert_eq!(result["searched"], 3);
}
